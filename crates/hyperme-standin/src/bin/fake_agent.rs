//! The fake Claude Code as a program, for the tests of the contract check. It plays the user's
//! MCP server too.

fn main() {
    if !hyperme_standin::mcp_program::run_if_asked() {
        hyperme_standin::fake_agent::run();
    }
}
