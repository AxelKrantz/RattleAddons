//! Starts `rattle-lsp` from $PATH for Rattle files.

use zed_extension_api::{self as zed, LanguageServerId, Result, Worktree};

struct Rattle;

impl zed::Extension for Rattle {
    fn new() -> Self {
        Rattle
    }

    fn language_server_command(&mut self, _id: &LanguageServerId, worktree: &Worktree) -> Result<zed::Command> {
        let command = worktree
            .which("rattle-lsp")
            .ok_or_else(|| "rattle-lsp is not on $PATH: build it from rattle-lsp/ and put it there".to_string())?;
        Ok(zed::Command { command, args: vec![], env: worktree.shell_env() })
    }
}

zed::register_extension!(Rattle);
