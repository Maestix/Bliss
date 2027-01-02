use super::*;

fn config() -> Doh {
    Doh {
        enabled: true,
        ..Doh::default()
    }
}

fn answer(q: &[u8]) -> Vec<u8> {
    let mut r = q.to_vec();
    r[2..4].copy_from_slice(&[0x81, 0x80]);
    r[7] = 1;
    r.extend([0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 203, 0, 113, 2]);
    r
}

fn no_network() -> Arc<Dial> {
    Arc::new(|_, _| panic!("unexpected transport"))
}

#[test]
fn custom_resolver_requires_https_and_a_bootstrap_address() {
    let mut c = Doh {
        provider: "custom".into(),
        custom: "https://dns.example.net/query/private".into(),
        ..config()
    };
    assert!(validate(&c).is_err());
    c.ip = "203.0.113.1".into();
    assert!(validate(&c).is_ok());
    assert!(!format!("{c:?}").contains("private"));
    for url in [
        "http://dns.example.net",
        "https://user@dns.example.net",
        "https://dns.example.net:53/",
    ] {
        c.custom = url.into();
        assert!(validate(&c).is_err());
    }
}

#[test]
fn wire_checks_question_id_compression_bounds_and_size() {
    let q = wire::query("a.example").unwrap();
    let r = answer(&q);
    assert!(valid_response(&q, &r));
    for i in 0..r.len() {
        assert!(!valid_response(&q, &r[..i]));
    }
    for idx in [0, 13, q.len() + 1] {
        let mut corrupt = r.clone();
        corrupt[idx] = 255;
        assert!(!valid_response(&q, &corrupt));
    }
    let tc = Question::parse(&q).unwrap().fit(&q, vec![0; 513]);
    assert_ne!(tc[2] & 2, 0);
    assert_eq!(tc.len(), q.len());
    let mut edns = q;
    edns[11] = 1;
    edns.extend([0, 0, 41, 16, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(Question::parse(&edns).unwrap().udp, 1232);
}

#[tokio::test]
async fn cache_rewrites_id_and_decrements_ttl_without_touching_original() {
    let dns = Resolver::new(config(), no_network());
    let mut q = wire::query("example.net").unwrap();
    let packet = answer(&q);
    let parsed = wire::parse(&q, &packet).unwrap();
    dns.state.lock().unwrap().entries.insert(
        q.clone(),
        Entry {
            packet,
            parsed,
            at: Instant::now() - Duration::from_secs(5),
        },
    );
    q[..2].copy_from_slice(&[47, 93]);
    let r = dns.exchange(&q).await.unwrap();
    assert_eq!(&r[..2], &[47, 93]);
    let parsed = wire::parse(&q, &r).unwrap();
    assert!((1..=55).contains(&parsed.life));
    assert_eq!(parsed.address, Some(Ipv4Addr::new(203, 0, 113, 2)));
    assert_eq!(dns.status().available, None);
    assert!(dns.status().log.is_empty());
    dns.clear();
    assert_eq!(dns.status().cached, 0);
}

#[tokio::test]
async fn block_applies_to_whole_labels_without_an_upstream() {
    let dns = Resolver::new(
        Doh {
            blocked: "Ads.example., tracker.example".into(),
            log: true,
            ..config()
        },
        no_network(),
    );
    assert!(!matches_domain("badads.example", "ads.example"));
    for i in 0..25 {
        let q = wire::query(&format!("{i}.ads.EXAMPLE")).unwrap();
        let r = dns.exchange(&q).await.unwrap();
        assert_eq!(r[3] & 15, 3);
    }
    let status = dns.status();
    assert_eq!(status.log.len(), 20);
    assert_eq!(status.log[0].domain, "24.ads.example");
    assert_eq!(status.log[0].kind, "A");
    assert!(status.log[0].at > 0);
    assert_eq!(status.available, None);
    assert!(!format!("{:?}", dns.status()).contains("ads.example"));
    dns.clear();
    assert!(dns.status().log.is_empty());
}

#[tokio::test]
async fn split_dns_never_falls_back_to_public_resolvers() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let seen = attempts.clone();
    let dns = Resolver::new(
        Doh {
            fallback: true,
            local_domains: "office.example".into(),
            local_url: "https://dns.example.net/dns-query".into(),
            local_ip: "192.168.1.2".into(),
            ..config()
        },
        Arc::new(move |addr, proxy| {
            seen.lock().unwrap().push((addr.to_string(), proxy));
            Box::pin(async { Err(failed()) })
        }),
    );
    assert!(dns.lookup("mail.office.example").await.is_err());
    assert_eq!(
        attempts.lock().unwrap().as_slice(),
        &[("192.168.1.2:443".into(), false)]
    );
    attempts.lock().unwrap().clear();
    assert!(dns.lookup("example.net").await.is_err());
    assert_eq!(
        attempts.lock().unwrap().as_slice(),
        &[("1.1.1.1:443".into(), true), ("9.9.9.9:443".into(), true)]
    );
}

#[tokio::test]
#[ignore = "contacts public DoH servers using a reserved test name"]
async fn live_https_post() {
    let dns = Resolver::new(
        Doh {
            provider: "auto".into(),
            proxy: false,
            ..config()
        },
        Arc::new(|addr, proxy| {
            Box::pin(async move {
                assert!(!proxy);
                let socket = tokio::net::TcpStream::connect(addr).await?;
                Ok(Box::new(socket) as Connection)
            })
        }),
    );
    dns.probe().await;
    eprintln!("{}", dns.status().results);
    assert!(dns.lookup("example.net").await.is_ok());
}

#[tokio::test]
async fn implicit_local_names_never_reach_either_public_resolver() {
    let dns = Resolver::new(
        Doh {
            fallback: true,
            ..config()
        },
        no_network(),
    );
    for name in [
        "printer",
        "printer.LAN.",
        "nas.home.arpa",
        "home.arpa",
        "host.local",
        "x.internal",
        "router.localdomain",
        "foo.home",
        "localhost",
    ] {
        assert!(dns.lookup(name).await.is_err(), "{name}");
    }
}

#[test]
fn wire_only_folds_case_in_the_name() {
    let mut q = wire::query("example.net").unwrap();
    let end = q.len();
    q[end - 3] = 65;
    let mut reply = Question::parse(&q).unwrap().error(&q, 0);
    reply[13] = b'E';
    assert!(valid_response(&q, &reply));
    reply[end - 3] = 97;
    assert!(!valid_response(&q, &reply));
    reply[end - 3] = 65;
    reply[end - 1] = 2;
    assert!(!valid_response(&q, &reply));
}

#[tokio::test]
async fn dropping_an_unfinished_probe_allows_another() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let dns = Resolver::new(
        config(),
        Arc::new(move |_, _| {
            if seen.fetch_add(1, Ordering::Relaxed) == 0 {
                Box::pin(std::future::pending())
            } else {
                Box::pin(async { Err(failed()) })
            }
        }),
    );
    {
        let mut probe = std::pin::pin!(dns.probe());
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(probe.as_mut().poll(&mut cx).is_pending());
        assert!(dns.status().testing);
        dns.probe().await;
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }
    assert!(!dns.status().testing);
    dns.probe().await;
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    assert_eq!(dns.status().available, Some(false));
    assert!(!dns.status().testing);
}

#[test]
fn status_excludes_expired_records_without_a_second_lookup() {
    let dns = Resolver::new(config(), no_network());
    let q = wire::query("expired.example").unwrap();
    let packet = answer(&q);
    let parsed = wire::parse(&q, &packet).unwrap();
    let at = Instant::now().checked_sub(Duration::from_secs(61)).unwrap();
    dns.state
        .lock()
        .unwrap()
        .entries
        .insert(q, Entry { packet, parsed, at });
    assert_eq!(dns.status().cached, 0);
}
