//! `debug`: Soar's kernel-debugging command. Its help screen is Soar's; `debug time` and
//! `debug port` work; the rest reach Soar kernel internals (memory pools, the symbol table).

use super::Agent;

const DEBUG_INTRO: &str = "The debug command contains low-level technical debugging commands.\n\nUse 'debug ?' to learn more about the debug command.\n";
const DEBUG_HELP: &str = "======================================================================\n                     Debug Commands and Settings                      \n======================================================================\nallocate [pool blocks]         Allocates extra memory to a memory pool\ninternal-symbols                                   Prints symbol table\nport                                             Prints listening port\ntime <command> [args]           Executes command and prints time spent\n";

impl Agent {
    /// `debug`.
    pub(crate) fn cmd_debug(&mut self, argv: &[String]) -> Result<String, String> {
        match argv.get(1).map(|s| s.as_str()) {
            None => Ok(DEBUG_INTRO.into()),
            Some("?") | Some("help") => Ok(format!("{}command failed (see return string for details)\n", DEBUG_HELP)),
            Some("time") => {
                if argv.len() < 3 {
                    return Err("You must submit a command that you'd like timed.".into());
                }
                let t0 = std::time::Instant::now();
                let r = self.execute(&argv[2..].join(" "));
                let dt = t0.elapsed().as_secs_f64();
                Ok(format!("{}\n({}s) real\n", r, dt))
            }
            Some("port") => Ok("0\n".into()),
            Some("allocate") | Some("internal-symbols") => {
                Err(format!("Warning: memory pools and the symbol table are Soar kernel internals, not supported in {}.", crate::PRODUCT))
            }
            Some(x) => Err(format!("Debug| Invalid command: {}.\n\nSyntax: Debug [command]", x)),
        }
    }
}
