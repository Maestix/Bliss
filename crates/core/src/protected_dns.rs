//! Resolve inside Bliss, before an outbound can invoke the system resolver.
use crate::{Route, Serving, Target};
use bliss_dns::{Dial, Question, Resolver};
use std::{io, sync::Arc, time::Duration};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

impl Serving {
    pub fn resolver(&self) -> Option<Arc<Resolver>> {
        self.dns.read().expect("DNS policy").clone()
    }
    pub fn dns_changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.dns_epoch.subscribe()
    }
    pub fn dns_interface(&self, dial: Arc<Dial>) {
        *self.outside.write().expect("DNS interface") = Some(dial)
    }
    pub fn configure_dns(&self, config: &bliss_proto::Doh) {
        if self.resolver().as_ref().map(|d| d.config()) == config.enabled.then_some(config) {
            return;
        }
        self.start_dns_session(config);
    }

    /// Start fresh even if the preferences are unchanged. A server switch
    /// invalidates cached answers, timings and pooled HTTPS connections.
    pub fn start_dns_session(&self, config: &bliss_proto::Doh) {
        let next = config.enabled.then(|| {
            let outbound = self.outbound.clone();
            let outside = self.outside.clone();
            let dial: Arc<Dial> = Arc::new(move |addr, proxy| {
                let outbound = outbound.clone();
                let direct = outside.read().expect("DNS interface").clone();
                Box::pin(async move {
                    if proxy {
                        return outbound.connect_tcp(&Target::Socket(addr)).await;
                    }
                    if let Some(dial) = direct {
                        return dial(addr, false).await;
                    }
                    Ok(Box::new(tokio::net::TcpStream::connect(addr).await?)
                        as bliss_dns::Connection)
                })
            });
            Arc::new(Resolver::new(config.clone(), dial))
        });
        *self.dns.write().expect("DNS policy") = next.clone();
        self.dns_epoch.send_modify(|n| *n = n.wrapping_add(1));
        if config.provider == "auto"
            && let Some(dns) = next
        {
            tokio::spawn(async move {
                dns.probe().await;
            });
        }
    }
    pub fn dns_action(&self, check: bool) {
        if let Some(dns) = self.resolver() {
            if check {
                tokio::spawn(async move {
                    dns.probe().await;
                });
            } else {
                dns.clear()
            }
        }
    }
    pub async fn destination(&self, target: &Target, route: Route) -> io::Result<Target> {
        let (Some(dns), Target::Domain { host, port }) = (self.resolver(), target) else {
            return Ok(target.clone());
        };
        if let Ok(ip) = host.parse() {
            return Ok(Target::Socket(std::net::SocketAddr::new(ip, *port)));
        }
        if dns.blocked(host) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Domain blocked by DNS policy",
            ));
        }
        if route == Route::Vpn && dns.config().vpn && !dns.local_zone(host) {
            if self.vpn().and_then(|v| v.vpn_dns()).is_none() {
                return Err(io::Error::other("VPN DNS unavailable"));
            }
            return Ok(target.clone());
        }
        let ip = dns.lookup(host).await?;
        Ok(Target::Socket((ip, *port).into()))
    }

    // Work DNS stays inside the work VPN. Its absence is never a reason
    // to submit a private hostname to a public resolver.
    async fn vpn_query(&self, q: &[u8]) -> io::Result<Vec<u8>> {
        let vpn = self.vpn().ok_or_else(crate::interface::no_vpn)?;
        let addr = vpn.vpn_dns().ok_or_else(crate::interface::no_vpn)?;
        let mut stream = vpn.connect_tcp(&Target::Socket(addr)).await?;
        stream.write_u16(q.len() as u16).await?;
        stream.write_all(q).await?;
        let mut r = vec![0; stream.read_u16().await? as usize];
        stream.read_exact(&mut r).await?;
        if !bliss_dns::valid_response(q, &r) {
            return Err(io::Error::other("Invalid VPN DNS response"));
        }
        Ok(r)
    }
    pub async fn dns_reply(&self, q: &[u8]) -> Option<Vec<u8>> {
        let question = Question::parse(q)?;
        let dns = self.resolver()?;
        let via_vpn = dns.config().vpn
            && !dns.blocked(&question.name)
            && !dns.local_zone(&question.name)
            && self.router().uses_vpn_dns(&question.name);
        let reply = if via_vpn {
            tokio::time::timeout(Duration::from_secs(6), self.vpn_query(q))
                .await
                .ok()
                .and_then(Result::ok)
        } else {
            dns.exchange(q).await.ok()
        };
        Some(reply.unwrap_or_else(|| question.error(q, 2)))
    }
    pub async fn dns_tcp<S: AsyncRead + AsyncWrite + Unpin>(
        &self,
        mut stream: S,
        transform: impl Fn(&[u8], Vec<u8>) -> Vec<u8>,
    ) -> io::Result<()> {
        loop {
            let mut changes = self.dns_changes();
            if self.resolver().is_none() {
                return Ok(());
            }
            let one = async {
                let mut q = vec![0; stream.read_u16().await? as usize];
                stream.read_exact(&mut q).await?;
                let reply = self
                    .dns_reply(&q)
                    .await
                    .ok_or_else(|| io::Error::other("invalid DNS query"))?;
                let reply = transform(&q, reply);
                stream.write_u16(reply.len() as u16).await?;
                stream.write_all(&reply).await
            };
            tokio::select! {
                _ = changes.changed() => return Ok(()),
                result = tokio::time::timeout(Duration::from_secs(30), one) => result??,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EngineInfo, Router, SocksOutbound, Tracker};
    use bliss_proto::Doh;

    #[tokio::test]
    #[ignore = "contacts a public DoH endpoint through a loopback SOCKS server"]
    async fn live_doh_through_the_selected_outbound() {
        let bridge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let outbound = SocksOutbound::new(
            bridge.local_addr().unwrap(),
            EngineInfo {
                kind: "test",
                version: String::new(),
                external: true,
            },
        );
        let serving = Serving::new(
            Arc::new(outbound),
            Arc::new(Tracker::new()),
            Arc::new(Router::proxy_everything()),
        );
        let (reached, ack) = tokio::sync::oneshot::channel();
        let proxy = tokio::spawn(async move {
            let (mut stream, _) = bridge.accept().await.unwrap();
            let addr = "1.1.1.1:443".parse::<std::net::SocketAddr>().unwrap();
            assert_eq!(
                crate::socks5::accept(&mut stream).await.unwrap(),
                Target::Socket(addr)
            );
            let mut remote = tokio::net::TcpStream::connect(addr).await.unwrap();
            crate::socks5::reply(&mut stream, 0).await.unwrap();
            reached.send(()).unwrap();
            let _ = tokio::io::copy_bidirectional(&mut stream, &mut remote).await;
        });
        serving.configure_dns(&Doh {
            enabled: true,
            ..Default::default()
        });
        let resolved = serving
            .destination(&Target::domain("example.net", 443), Route::Proxy)
            .await
            .unwrap();
        assert!(matches!(resolved, Target::Socket(_)));
        tokio::time::timeout(Duration::from_secs(1), ack)
            .await
            .unwrap()
            .unwrap();
        proxy.abort();
    }

    #[tokio::test]
    async fn dns_over_tcp_handles_multiple_queries_and_stops_on_policy_change() {
        let serving = Serving::new(
            Arc::new(SocksOutbound::new(
                "127.0.0.1:1".parse().unwrap(),
                EngineInfo {
                    kind: "test",
                    version: String::new(),
                    external: true,
                },
            )),
            Arc::new(Tracker::new()),
            Arc::new(Router::proxy_everything()),
        );
        let cfg = Doh {
            enabled: true,
            blocked: "example".into(),
            ..Doh::default()
        };
        serving.configure_dns(&cfg);
        let target = Target::domain("ads.example", 443);
        assert!(serving.destination(&target, Route::Proxy).await.is_err());
        assert!(serving.destination(&target, Route::Direct).await.is_err());
        let (mut client, server) = tokio::io::duplex(1024);
        let task = serving.dns_tcp(server, |_, r| r);
        let requests = async {
            let mut q = vec![
                0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 3, 97, 100, 115, 7, 101, 120, 97, 109, 112,
                108, 101, 0, 0, 1, 0, 1,
            ];
            for id in [15, 28] {
                q[1] = id;
                client.write_u16(q.len() as u16).await.unwrap();
                client.write_all(&q).await.unwrap();
                let mut r = vec![0; client.read_u16().await.unwrap() as usize];
                client.read_exact(&mut r).await.unwrap();
                assert_eq!(r[1], id);
                assert_eq!(r[3] & 15, 3);
            }
            serving.configure_dns(&Doh::default());
            assert!(serving.resolver().is_none());
            assert_eq!(client.read(&mut [0]).await.unwrap(), 0);
        };
        let (result, ()) = tokio::time::timeout(Duration::from_secs(2), async {
            tokio::join!(task, requests)
        })
        .await
        .unwrap();
        result.unwrap();
    }

    fn under_rules(rules: Vec<bliss_proto::Rule>) -> Serving {
        let cfg = bliss_proto::Routing {
            rules,
            ..Default::default()
        };
        let serving = Serving::new(
            Arc::new(SocksOutbound::new(
                "127.0.0.1:1".parse().unwrap(),
                EngineInfo {
                    kind: "test",
                    version: String::new(),
                    external: true,
                },
            )),
            Arc::new(Tracker::new()),
            Arc::new(Router::build(&cfg, std::path::Path::new("/nonexistent"))),
        );
        serving.dns_interface(Arc::new(|_, _| panic!("unexpected public DNS lookup")));
        serving
    }
    const WORK: &[u8] = b"\x12\x34\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x06office\x07example\x00\x00\x01\x00\x01";

    #[tokio::test]
    async fn ambiguous_work_lookups_never_escape_when_vpn_is_down() {
        use bliss_proto::{Action, Rule};
        for rule in [
            Rule {
                port: vec!["8443".into()],
                ..Default::default()
            },
            Rule {
                process: vec!["work.exe".into()],
                ..Default::default()
            },
            Rule {
                network: vec!["udp".into()],
                domain: vec!["office.example".into()],
                ..Default::default()
            },
        ] {
            let serving = under_rules(vec![Rule {
                action: Action::Vpn,
                ..rule
            }]);
            serving.configure_dns(&Doh {
                enabled: true,
                proxy: false,
                ..Default::default()
            });
            let answer = serving.dns_reply(WORK).await.unwrap();
            assert_eq!(answer[3] & 15, 2);
        }
    }

    #[tokio::test]
    async fn blocks_apply_before_work_dns_with_or_without_a_vpn() {
        let serving = under_rules(vec![bliss_proto::Rule {
            action: bliss_proto::Action::Vpn,
            domain: vec!["office.example".into()],
            ..Default::default()
        }]);
        serving.configure_dns(&Doh {
            enabled: true,
            proxy: false,
            blocked: "Office.Example".into(),
            ..Default::default()
        });
        assert_eq!(serving.dns_reply(WORK).await.unwrap()[3] & 15, 3);
        serving.set_vpn(Some(Arc::new(crate::Through::new(
            1,
            "127.0.0.1".parse().unwrap(),
            vec!["127.0.0.1:1".parse().unwrap()],
            EngineInfo {
                kind: "test",
                version: String::new(),
                external: true,
            },
        ))));
        let host = Target::domain("ads.office.example.", 443);
        assert!(serving.destination(&host, Route::Vpn).await.is_err());
        assert_eq!(serving.dns_reply(WORK).await.unwrap()[3] & 15, 3);
    }
}
