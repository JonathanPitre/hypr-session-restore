/// CLI integration tests.
///
/// These spawn the actual hypr-persist binary and verify its output.
/// Commands that need Hyprland are expected to fail gracefully.
#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;
    use std::process::Command;

    fn cargo_bin() -> Command {
        let mut cmd = Command::new("cargo");
        cmd.args(["run", "--quiet", "--"]);
        cmd.env_remove("HYPRLAND_INSTANCE_SIGNATURE");
        cmd
    }

    #[test]
    fn cli_help() {
        let output = cargo_bin().arg("--help").output().unwrap();
        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains("hypr-persist"));
        assert!(stdout.contains("save"));
        assert!(stdout.contains("restore"));
        assert!(stdout.contains("list"));
        assert!(stdout.contains("delete"));
        assert!(stdout.contains("resolve"));
        assert!(stdout.contains("status"));
    }

    #[test]
    fn cli_version() {
        let output = cargo_bin().arg("--version").output().unwrap();
        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains("hypr-persist"));
        assert!(stdout.contains("0.1.2"));
    }

    #[test]
    fn cli_list_empty() {
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("test.toml");
        let session_dir = dir.path().join("sessions");
        std::fs::create_dir_all(&session_dir).unwrap();

        std::fs::write(
            &config_path,
            format!(
                "[general]\nsession_dir = \"{}\"\n",
                session_dir.to_string_lossy()
            ),
        )
        .unwrap();

        let output = cargo_bin()
            .args(["--config", config_path.to_str().unwrap(), "list"])
            .output()
            .unwrap();

        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains("No saved sessions"));
    }

    #[test]
    fn cli_list_with_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let session_dir = dir.path().join("sessions");
        std::fs::create_dir_all(&session_dir).unwrap();

        // Write a fake session file
        std::fs::write(
            session_dir.join("work.toml"),
            "[session]\nname = \"work\"\ntimestamp = 1700000000\n",
        )
        .unwrap();

        let config_path = dir.path().join("test.toml");
        std::fs::write(
            &config_path,
            format!(
                "[general]\nsession_dir = \"{}\"\n",
                dir.path().to_string_lossy()
            ),
        )
        .unwrap();

        let output = cargo_bin()
            .args(["--config", config_path.to_str().unwrap(), "list"])
            .output()
            .unwrap();

        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains("work"));
    }

    #[test]
    fn cli_delete_nonexistent() {
        let dir = tempfile::tempdir().unwrap();
        let session_dir = dir.path().join("sessions");
        std::fs::create_dir_all(&session_dir).unwrap();

        let config_path = dir.path().join("test.toml");
        std::fs::write(
            &config_path,
            format!(
                "[general]\nsession_dir = \"{}\"\n",
                dir.path().to_string_lossy()
            ),
        )
        .unwrap();

        let output = cargo_bin()
            .args([
                "--config",
                config_path.to_str().unwrap(),
                "delete",
                "nonexistent",
            ])
            .output()
            .unwrap();

        // Should succeed (no error, just a warning)
        assert!(output.status.success());
    }

    #[test]
    fn cli_save_without_hyprland() {
        let output = cargo_bin().args(["save"]).output().unwrap();

        // Should fail because Hyprland is not running (no HYPRLAND_INSTANCE_SIGNATURE)
        assert!(!output.status.success());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.contains("HYPRLAND_INSTANCE_SIGNATURE")
                || stderr.contains("Hyprland")
                || stderr.contains("not set")
        );
    }

    #[test]
    fn cli_restore_missing_session() {
        let dir = tempfile::tempdir().unwrap();
        let session_dir = dir.path().join("sessions");
        std::fs::create_dir_all(&session_dir).unwrap();

        let config_path = dir.path().join("test.toml");
        std::fs::write(
            &config_path,
            format!(
                "[general]\nsession_dir = \"{}\"\n",
                dir.path().to_string_lossy()
            ),
        )
        .unwrap();

        let output = cargo_bin()
            .args([
                "--config",
                config_path.to_str().unwrap(),
                "restore",
                "nonexistent",
            ])
            .output()
            .unwrap();

        assert!(!output.status.success());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("not found"));
    }

    #[test]
    fn cli_status_without_hyprland() {
        let output = cargo_bin().args(["status"]).output().unwrap();

        // status should report Hyprland is not reachable and exit non-zero
        // (it calls process::exit(1) when it can't connect)
        assert!(!output.status.success());
    }

    #[test]
    fn cli_resolve_without_hyprland() {
        // resolve should still attempt .desktop file lookup even without Hyprland
        // (it tries to get pid from hyprctl but falls back to -1)
        let output = cargo_bin().args(["resolve", "firefox"]).output().unwrap();

        // May succeed (finds .desktop file) or fail (no Hyprland for pid lookup)
        // Either way it shouldn't panic
        let _ = output.status;
    }

    #[test]
    fn cli_invalid_subcommand() {
        let output = cargo_bin().arg("frobnicate").output().unwrap();
        assert!(!output.status.success());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("error") || stderr.contains("unrecognized"));
    }

    #[test]
    fn cli_pin_shows_star_and_clears() {
        let dir = tempfile::tempdir().unwrap();
        let session_dir = dir.path().join("sessions");
        std::fs::create_dir_all(&session_dir).unwrap();
        std::fs::write(
            session_dir.join("work.toml"),
            "[session]\nname = \"work\"\ntimestamp = 1700000000\n",
        )
        .unwrap();

        let config_path = dir.path().join("test.toml");
        std::fs::write(
            &config_path,
            format!(
                "[general]\nsession_dir = \"{}\"\n",
                dir.path().to_string_lossy()
            ),
        )
        .unwrap();
        let cfg = config_path.to_str().unwrap();

        let missing = cargo_bin()
            .args(["--config", cfg, "pin", "missing"])
            .output()
            .unwrap();
        assert!(!missing.status.success());

        let pinned = cargo_bin()
            .args(["--config", cfg, "pin", "work"])
            .output()
            .unwrap();
        assert!(
            pinned.status.success(),
            "{}",
            String::from_utf8_lossy(&pinned.stderr)
        );

        let listed = cargo_bin()
            .args(["--config", cfg, "list"])
            .output()
            .unwrap();
        let stdout = String::from_utf8(listed.stdout).unwrap();
        assert!(stdout.contains("* work"), "{stdout}");

        let cleared = cargo_bin()
            .args(["--config", cfg, "pin", "--clear"])
            .output()
            .unwrap();
        assert!(cleared.status.success());
        let listed = cargo_bin()
            .args(["--config", cfg, "list"])
            .output()
            .unwrap();
        let stdout = String::from_utf8(listed.stdout).unwrap();
        assert!(stdout.contains("work"));
        assert!(!stdout.contains('*'), "{stdout}");
    }

    #[test]
    fn cli_restore_dry_run_prints_plan_without_connecting() {
        let dir = tempfile::tempdir().unwrap();
        let session_dir = dir.path().join("sessions");
        std::fs::create_dir_all(&session_dir).unwrap();
        let session_file = session_dir.join("work.toml");
        std::fs::write(
            &session_file,
            "[session]\nname = \"work\"\ntimestamp = 1700000000\n\n[[window]]\napp_id = \"foot\"\nlaunch_cmd = \"foot\"\nworkspace = \"1\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&session_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::set_permissions(&session_file, std::fs::Permissions::from_mode(0o644)).unwrap();

        let config_path = dir.path().join("test.toml");
        std::fs::write(
            &config_path,
            format!(
                "[general]\nsession_dir = \"{}\"\nnotify = false\n",
                dir.path().to_string_lossy()
            ),
        )
        .unwrap();

        let output = cargo_bin()
            .args([
                "--config",
                config_path.to_str().unwrap(),
                "restore",
                "--dry-run",
                "work",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(
            stdout.contains("exec [workspace 1 silent] foot"),
            "{stdout}"
        );
        assert_eq!(
            std::fs::metadata(&session_dir)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o755
        );
        assert_eq!(
            std::fs::metadata(&session_file)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o644
        );
    }

    #[test]
    fn cli_restore_class_filters_the_dry_run_plan() {
        let dir = tempfile::tempdir().unwrap();
        let session_dir = dir.path().join("sessions");
        std::fs::create_dir_all(&session_dir).unwrap();
        std::fs::write(
            session_dir.join("work.toml"),
            "[session]\nname = \"work\"\ntimestamp = 1700000000\n\n[[window]]\napp_id = \"com.t3tools.T3Code\"\nlaunch_cmd = \"t3code\"\nworkspace = \"3\"\n\n[[window]]\napp_id = \"foot\"\nlaunch_cmd = \"foot\"\nworkspace = \"1\"\n",
        )
        .unwrap();
        let config_path = dir.path().join("test.toml");
        std::fs::write(
            &config_path,
            format!(
                "[general]\nsession_dir = \"{}\"\nnotify = false\n",
                dir.path().to_string_lossy()
            ),
        )
        .unwrap();
        let restore = |class: &str| {
            cargo_bin()
                .args(["--config", config_path.to_str().unwrap(), "restore"])
                .args(["work", "--dry-run", "--class", class])
                .output()
                .unwrap()
        };

        let matching = restore(r"^com\.t3tools\.T3Code$");
        assert!(matching.status.success());
        assert_eq!(
            String::from_utf8(matching.stdout).unwrap(),
            "exec [workspace 3 silent] t3code\n"
        );

        let unmatched = restore("^t3code$");
        assert_eq!(unmatched.status.code(), Some(1));
        assert_eq!(unmatched.stdout, b"");
        assert!(
            String::from_utf8_lossy(&unmatched.stderr)
                .contains("no window in session 'work' has a class matching '^t3code$'")
        );

        let invalid = restore("(");
        assert_eq!(invalid.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&invalid.stderr).contains("regex parse error"));
    }

    #[test]
    fn cli_status_json_parses_when_hyprland_is_down() {
        let dir = tempfile::tempdir().unwrap();
        let session_dir = dir.path().join("sessions");
        std::fs::create_dir_all(&session_dir).unwrap();
        std::fs::write(
            session_dir.join("work.toml"),
            "[session]\nname = \"work\"\ntimestamp = 1700000000\n\n[[window]]\napp_id = \"foot\"\nlaunch_cmd = \"foot\"\nworkspace = \"1\"\n",
        )
        .unwrap();

        let config_path = dir.path().join("test.toml");
        std::fs::write(
            &config_path,
            format!(
                "[general]\nsession_dir = \"{}\"\nnotify = false\n",
                dir.path().to_string_lossy()
            ),
        )
        .unwrap();

        let output = cargo_bin()
            .args([
                "--config",
                config_path.to_str().unwrap(),
                "status",
                "--json",
            ])
            .output()
            .unwrap();
        assert!(!output.status.success());
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(value["schemaVersion"], 1);
        assert_eq!(value["hyprlandRunning"], false);
        assert_eq!(value["windows"], 0);
        assert_eq!(value["latest"]["name"], "work");
        assert_eq!(value["latest"]["savedAt"], 1_700_000_000);
        assert_eq!(value["latest"]["windows"], 1);
        assert!(value["pin"].is_null());
        assert!(value["disabled"].is_boolean());
        assert_eq!(value["restoreOnStart"], true);
        assert!(value["sessionDir"].as_str().unwrap().ends_with("sessions"));
    }

    #[test]
    fn cli_verbose_delete_keeps_log_off_stdout() {
        let dir = tempfile::tempdir().unwrap();
        let session_dir = dir.path().join("sessions");
        std::fs::create_dir_all(&session_dir).unwrap();
        let config_path = dir.path().join("test.toml");
        std::fs::write(
            &config_path,
            format!(
                "[general]\nsession_dir = \"{}\"\n",
                session_dir.to_string_lossy()
            ),
        )
        .unwrap();

        let output = cargo_bin()
            .env_remove("RUST_LOG")
            .args([
                "-v",
                "--config",
                config_path.to_str().unwrap(),
                "delete",
                "nonexistent",
            ])
            .output()
            .unwrap();

        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(stdout.trim(), "Deleted session 'nonexistent'.");
        assert!(stderr.contains("not found"), "{stderr}");
        assert!(!stdout.contains("not found"), "{stdout}");
    }

    #[test]
    fn cli_status_reads_pinned_session_without_last() {
        let dir = tempfile::tempdir().unwrap();
        let session_dir = dir.path().join("sessions");
        std::fs::create_dir_all(&session_dir).unwrap();
        std::fs::write(
            session_dir.join("work.toml"),
            "[session]\nname = \"work\"\ntimestamp = 1700000000\n\n[[window]]\napp_id = \"foot\"\nlaunch_cmd = \"foot\"\nworkspace = \"1\"\n",
        )
        .unwrap();
        let config_path = dir.path().join("test.toml");
        std::fs::write(
            &config_path,
            format!("[general]\nsession_dir = \"{}\"\n", dir.path().display()),
        )
        .unwrap();
        let cfg = config_path.to_str().unwrap();
        let pinned = cargo_bin()
            .args(["--config", cfg, "pin", "work"])
            .output()
            .unwrap();
        assert!(pinned.status.success());
        assert!(!session_dir.join("last.toml").exists());

        let runtime = dir.path().join("runtime");
        let socket_dir = runtime.join("hypr/status-test");
        std::fs::create_dir_all(&socket_dir).unwrap();
        let listener = UnixListener::bind(socket_dir.join(".socket.sock")).unwrap();
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = String::new();
                stream.read_to_string(&mut request).unwrap();
                assert_eq!(request, "j/clients");
                stream.write_all(b"[]").unwrap();
            }
        });
        let text = cargo_bin()
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("HYPRLAND_INSTANCE_SIGNATURE", "status-test")
            .args(["--config", cfg, "status"])
            .output()
            .unwrap();
        assert!(text.status.success());
        let stdout = String::from_utf8(text.stdout).unwrap();
        assert!(stdout.contains("Saved session 'work': 1 apps"), "{stdout}");
        assert!(!stdout.contains("No saved session."), "{stdout}");

        let json = cargo_bin()
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("HYPRLAND_INSTANCE_SIGNATURE", "status-test")
            .args(["--config", cfg, "status", "--json"])
            .output()
            .unwrap();
        assert!(json.status.success());
        let value: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
        assert_eq!(value["pin"], "work");
        assert_eq!(value["latest"]["name"], "work");
        assert_eq!(value["latest"]["windows"], 1);
        assert_eq!(value["latest"]["pinned"], true);
        assert!(!session_dir.join("last.toml").exists());
        server.join().unwrap();
    }

    #[test]
    fn cli_verbose_status_json_stays_one_json_object() {
        let dir = tempfile::tempdir().unwrap();
        let session_dir = dir.path().join("sessions");
        std::fs::create_dir_all(&session_dir).unwrap();
        std::fs::write(
            session_dir.join("work.toml"),
            "[session]\nname = \"work\"\ntimestamp = 1700000000\n\n[[window]]\napp_id = \"foot\"\nlaunch_cmd = \"foot\"\nworkspace = \"1\"\n",
        )
        .unwrap();
        let config_path = dir.path().join("test.toml");
        std::fs::write(
            &config_path,
            format!(
                "[general]\nsession_dir = \"{}\"\nnotify = false\n",
                dir.path().to_string_lossy()
            ),
        )
        .unwrap();

        let output = cargo_bin()
            .env_remove("RUST_LOG")
            .args([
                "-v",
                "--config",
                config_path.to_str().unwrap(),
                "status",
                "--json",
            ])
            .output()
            .unwrap();

        let stdout = String::from_utf8(output.stdout).unwrap();
        let value: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
        assert_eq!(value["schemaVersion"], 1);
        assert!(!stdout.contains("INFO"), "{stdout}");
        assert!(!stdout.contains("WARN"), "{stdout}");
    }
}
