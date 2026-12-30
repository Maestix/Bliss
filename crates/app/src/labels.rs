//! Labels shared by the desktop window and the Android engine.

use bliss_proto::{Action, Flow, Protocol, Security, ServerConfig, TcpHeader, Transport};

/// What a server is, in the fewest words the list has room for: the protocol,
/// and what hides it. Hysteria 2 is TLS by nature, so it is not said.
pub fn kind(server: &ServerConfig) -> String {
    let name = server.protocol.name();
    match (&server.security, &server.transport) {
        (Security::None, _) | (_, Transport::Hysteria { .. }) => name.to_owned(),
        (Security::Tls(_), _) => format!("{name} · TLS"),
        (Security::Reality(_), _) => format!("{name} · REALITY"),
    }
}

/// The same in full: the transport when it is not plain TCP, and Vision.
pub fn how_it_hides(server: &ServerConfig) -> String {
    let mut parts = vec![server.protocol.name()];
    match &server.transport {
        Transport::Tcp {
            header: TcpHeader::None,
        }
        | Transport::None => {}
        Transport::Tcp {
            header: TcpHeader::Http { .. },
        } => parts.push("tcp-http"),
        Transport::Hysteria { obfs, .. } => {
            if obfs.is_some() {
                parts.push("salamander");
            }
        }
        other => parts.push(other.name()),
    }
    match (&server.security, &server.transport) {
        (Security::None, _) | (_, Transport::Hysteria { .. }) => {}
        (security, _) => parts.push(security.name()),
    }
    if let Protocol::Vless { flow, .. } = &server.protocol
        && *flow != Flow::None
    {
        parts.push("vision");
    }
    parts.join(" · ")
}

/// Russian agreement: 1 соединение, 2 соединения, 5 соединений.
///
/// Machine-written text gives itself away here more than anywhere else, and the
/// rule is four lines.
pub fn plural(n: u64, one: &str, few: &str, many: &str) -> String {
    let form = match (n % 10, n % 100) {
        (1, rest) if rest != 11 => one,
        (2..=4, rest) if !(12..=14).contains(&rest) => few,
        _ => many,
    };
    format!("{n} {form}")
}

pub fn action_key(action: Action) -> &'static str {
    match action {
        Action::Proxy => "proxy",
        Action::Direct => "direct",
        Action::Block => "block",
        Action::Vpn => "vpn",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn russian_plurals_agree() {
        let count = |n| plural(n, "соединение", "соединения", "соединений");
        assert_eq!(count(1), "1 соединение");
        assert_eq!(count(2), "2 соединения");
        assert_eq!(count(4), "4 соединения");
        assert_eq!(count(5), "5 соединений");
        assert_eq!(count(0), "0 соединений");
        // The teens are the exception that catches naive implementations.
        assert_eq!(count(11), "11 соединений");
        assert_eq!(count(12), "12 соединений");
        assert_eq!(count(14), "14 соединений");
        assert_eq!(count(21), "21 соединение");
        assert_eq!(count(22), "22 соединения");
        assert_eq!(count(111), "111 соединений");
        assert_eq!(count(121), "121 соединение");
    }
}
