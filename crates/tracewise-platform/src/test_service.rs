use super::*;

#[test]
fn test_daemon_plist_criteria() {
    let bin = Path::new("/Users/test/.tracewise/bin/tracewise");
    let log = Path::new("/Users/test/.tracewise/daemon.log");
    let xml = daemon_plist(bin, log);

    assert!(xml.contains("<key>KeepAlive</key><true/>"));
    assert!(xml.contains("<key>LegacyTimers</key><true/>"));
    assert!(xml.contains("<key>LowPriorityIO</key><true/>"));
    assert!(!xml.contains("<string>Background</string>"));
    assert!(xml.contains("<key>StandardErrorPath</key>"));
}

#[test]
fn test_sensor_plist_generation() {
    let bin = Path::new("/usr/local/libexec/tracewise/tracewise-sensor");
    let sock = Path::new("/var/run/tracewise.sock");
    let xml = sensor_plist(bin, sock);

    assert!(xml.contains("dev.tracewise.sensor"));
    assert!(xml.contains("--socket"));
}

#[test]
fn a_big_log_is_emptied_in_place_so_the_program_writing_it_carries_on_there() {
    use std::io::Write;
    let home = tempfile::tempdir().unwrap();
    let log = home.path().join("daemon.log");
    let mut writer = std::fs::OpenOptions::new().create(true).append(true).open(&log).unwrap();
    writer.write_all(&vec![b'x'; 10 * 1024 * 1024 + 1]).unwrap();
    rotate_log(home.path());
    writer.write_all(b"after\n").unwrap();
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "after\n");
    assert_eq!(std::fs::metadata(home.path().join("daemon.log.1")).unwrap().len(), 10 * 1024 * 1024 + 1);
}
