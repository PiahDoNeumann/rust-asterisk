//! ARI credential checks (issue #131).

use asterisk_ari::server::AriUser;
use asterisk_ari::{AriAuth, AriConfig, AriServer};

fn server() -> AriServer {
    AriServer::new(AriConfig {
        enabled: true,
        bind_address: "127.0.0.1:8088".to_string(),
        allowed_origins: vec![],
        auth_mode: "basic".to_string(),
        users: vec![
            AriUser { username: "alice".into(), password: "s3cretpw".into(), read_only: false },
            AriUser { username: "bob".into(), password: "hunter22".into(), read_only: true },
        ],
        pretty_print: false,
    })
}

fn basic(u: &str, p: &str) -> AriAuth {
    AriAuth::Basic { username: u.into(), password: p.into() }
}

#[test]
fn basic_accepts_correct_credentials() {
    let s = server();
    assert_eq!(s.authenticate(&basic("alice", "s3cretpw")).unwrap(), "alice");
    assert_eq!(s.authenticate(&basic("bob", "hunter22")).unwrap(), "bob");
}

#[test]
fn basic_rejects_wrong_password_at_every_mismatch_position() {
    let s = server();
    for wrong in ["X3cretpw", "s3crXtpw", "s3cretpX", "s3cretp", "s3cretpww", ""] {
        assert!(s.authenticate(&basic("alice", wrong)).is_err(), "{wrong}");
    }
    // Another user's password does not authenticate alice.
    assert!(s.authenticate(&basic("alice", "hunter22")).is_err());
    assert!(s.authenticate(&basic("nobody", "s3cretpw")).is_err());
}

#[test]
fn api_key_accepts_correct_and_rejects_wrong() {
    let s = server();
    assert_eq!(s.authenticate(&AriAuth::ApiKey("hunter22".into())).unwrap(), "bob");
    for wrong in ["Xunter22", "hunXer22", "hunter2X", "hunter2", "hunter222", ""] {
        assert!(s.authenticate(&AriAuth::ApiKey(wrong.into())).is_err(), "{wrong}");
    }
}
