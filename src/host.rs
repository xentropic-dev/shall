//! Runs requirements written `in python`: one Python process per file, asked
//! one question per line. This exists so Shall can be checked against
//! requirements the Shall language cannot yet express, by an evaluator that
//! shares nothing with Shall's own.

use serde_json::{json, Value as Json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

// Whatever the spec's Python prints goes to standard error, so it cannot be
// mistaken for an answer.
const DRIVER: &str = r#"
import json, sys
answers, sys.stdout = sys.stdout, sys.stderr
spec = {}
exec(compile(json.loads(sys.stdin.readline()), "the spec's python blocks", "exec"), spec)
for line in sys.stdin:
    asked = json.loads(line)
    try:
        reply = {"ok": spec[asked["requirement"]](*asked["args"])}
    except Exception as e:
        reply = {"error": f"{type(e).__name__}: {e}"}
    print(json.dumps(reply), file=answers, flush=True)
"#;

pub struct Host {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Host {
    pub fn start(source: &str) -> Result<Host, String> {
        let mut child = Command::new("python3")
            .args(["-I", "-c", DRIVER])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("could not start python3: {e}"))?;
        let mut stdin = child.stdin.take().expect("piped");
        let stdout = BufReader::new(child.stdout.take().expect("piped"));
        writeln!(stdin, "{}", json!(source)).map_err(|e| format!("could not reach python3: {e}"))?;
        Ok(Host { child, stdin, stdout })
    }

    pub fn call(&mut self, requirement: &str, args: &[Json]) -> Result<Json, String> {
        let gone = "python3 stopped; its error is above";
        writeln!(self.stdin, "{}", json!({ "requirement": requirement, "args": args })).map_err(|_| gone)?;
        let mut line = String::new();
        if self.stdout.read_line(&mut line).map_err(|_| gone)? == 0 {
            return Err(gone.to_string());
        }
        let reply: Json = serde_json::from_str(&line).map_err(|e| format!("an unreadable reply: {e}"))?;
        match (reply.get("ok"), reply.get("error")) {
            (Some(value), _) => Ok(value.clone()),
            (None, Some(why)) => Err(why.as_str().unwrap_or("an error").to_string()),
            _ => Err("a reply with neither an answer nor an error".to_string()),
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
