//! The macOS Keychain through the `security` tool, for the hand-run tools in `examples/`: one
//! generic password per account under one service the tool names, never the app's own. Values
//! never reach the output. Shared by `linear_live_check.rs` and `test_account.rs`.

use std::process::Command;

use hyperme_core::secrets::{SecretError, SecretStore};

#[derive(Debug)]
pub struct Keychain {
    service: &'static str,
    program: &'static str,
}

impl Keychain {
    /// A store of `service`'s items only, run through `program` (`security` outside tests; a
    /// test passes a fake that records its arguments). The caller picks a service of its own.
    pub fn new(service: &'static str, program: &'static str) -> Self {
        Keychain { service, program }
    }

    /// The service this store opens; read by `test_account.rs`'s tests only.
    #[allow(dead_code)]
    pub fn service(&self) -> &'static str {
        self.service
    }
}

impl SecretStore for Keychain {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        let out = Command::new(self.program)
            .args([
                "find-generic-password",
                "-s",
                self.service,
                "-a",
                account,
                "-w",
            ])
            .output()
            .map_err(|e| SecretError(e.to_string()))?;
        Ok(out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim_end().to_owned()))
    }

    fn set(&self, account: &str, value: &str) -> Result<(), SecretError> {
        let status = Command::new(self.program)
            .args([
                "add-generic-password",
                "-U",
                "-s",
                self.service,
                "-a",
                account,
                "-w",
                value,
            ])
            .output()
            .map_err(|e| SecretError(e.to_string()))?
            .status;
        status
            .success()
            .then_some(())
            .ok_or_else(|| SecretError("could not save to the keychain".to_owned()))
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        let _ = Command::new(self.program)
            .args(["delete-generic-password", "-s", self.service, "-a", account])
            .output();
        Ok(())
    }
}
