//! A line typed in the console: how it splits into arguments and what it may do.

use dbee_core::{Destructive, Error, Result};

// Read commands. Anything not listed counts as a write, so that a read-only
// connection fails closed.
const READS: &[&str] = &[
    "BITCOUNT",
    "BITFIELD_RO",
    "BITPOS",
    "DBSIZE",
    "DUMP",
    "ECHO",
    "EVALSHA_RO",
    "EVAL_RO",
    "EXISTS",
    "EXPIRETIME",
    "FCALL_RO",
    "GEODIST",
    "GEOHASH",
    "GEOPOS",
    "GEORADIUSBYMEMBER_RO",
    "GEORADIUS_RO",
    "GEOSEARCH",
    "GET",
    "GETBIT",
    "GETRANGE",
    "HEXISTS",
    "HGET",
    "HGETALL",
    "HKEYS",
    "HLEN",
    "HMGET",
    "HRANDFIELD",
    "HSCAN",
    "HSTRLEN",
    "HTTL",
    "HVALS",
    "INFO",
    "KEYS",
    "LASTSAVE",
    "LCS",
    "LINDEX",
    "LLEN",
    "LPOS",
    "LRANGE",
    "MGET",
    "PEXPIRETIME",
    "PFCOUNT",
    "PING",
    "PTTL",
    "RANDOMKEY",
    "SCAN",
    "SCARD",
    "SDIFF",
    "SINTER",
    "SINTERCARD",
    "SISMEMBER",
    "SMEMBERS",
    "SMISMEMBER",
    "SORT_RO",
    "SRANDMEMBER",
    "SSCAN",
    "STRLEN",
    "SUBSTR",
    "SUNION",
    "TIME",
    "TTL",
    "TYPE",
    "ZCARD",
    "ZCOUNT",
    "ZDIFF",
    "ZINTER",
    "ZINTERCARD",
    "ZLEXCOUNT",
    "ZMSCORE",
    "ZRANDMEMBER",
    "ZRANGE",
    "ZRANGEBYLEX",
    "ZRANGEBYSCORE",
    "ZRANK",
    "ZREVRANGE",
    "ZREVRANGEBYLEX",
    "ZREVRANGEBYSCORE",
    "ZREVRANK",
    "ZSCAN",
    "ZSCORE",
    "ZUNION",
    "XINFO",
    "XLEN",
    "XPENDING",
    "XRANGE",
    "XREAD",
    "XREVRANGE",
];

// Read forms of commands that can also write.
const READ_SUBCOMMANDS: &[(&str, &[&str])] = &[
    ("ACL", &["CAT", "WHOAMI"]),
    ("CLIENT", &["GETNAME", "ID", "INFO", "LIST"]),
    ("COMMAND", &["", "COUNT", "DOCS", "INFO", "LIST"]),
    ("CONFIG", &["GET"]),
    ("FUNCTION", &["LIST"]),
    ("MEMORY", &["USAGE", "STATS"]),
    ("OBJECT", &["ENCODING", "FREQ", "IDLETIME", "REFCOUNT"]),
    ("SLOWLOG", &["GET", "LEN"]),
];

// These would change or take over the connection that the rest of dbee shares.
const UNSUPPORTED: &[&str] = &[
    "ASKING",
    "AUTH",
    "BLMOVE",
    "BLMPOP",
    "BLPOP",
    "BRPOP",
    "BRPOPLPUSH",
    "BZMPOP",
    "BZPOPMAX",
    "BZPOPMIN",
    "DISCARD",
    "EXEC",
    "HELLO",
    "MONITOR",
    "MULTI",
    "PSUBSCRIBE",
    "PSYNC",
    "QUIT",
    "READONLY",
    "READWRITE",
    "RESET",
    "SELECT",
    "SSUBSCRIBE",
    "SUBSCRIBE",
    "SYNC",
    "UNWATCH",
    "WAIT",
    "WAITAOF",
    "WATCH",
];

/// A command of the console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    args: Vec<Vec<u8>>,
}

impl Command {
    /// Splits a line as `redis-cli` does: quotes group words, and double quotes
    /// accept escapes such as `\n` and `\xff`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for an empty line or broken quoting.
    pub fn parse(line: &str) -> Result<Self> {
        let args = split(line.as_bytes()).ok_or_else(|| invalid("unbalanced quotes"))?;
        if args.is_empty() {
            return Err(invalid("type a command"));
        }
        Ok(Self { args })
    }

    pub(crate) fn args(&self) -> &[Vec<u8>] {
        &self.args
    }

    // An argument in uppercase, or empty if there is none.
    fn word(&self, index: usize) -> String {
        self.args
            .get(index)
            .map(|arg| String::from_utf8_lossy(arg).to_ascii_uppercase())
            .unwrap_or_default()
    }

    fn has(&self, option: &str) -> bool {
        (1..self.args.len()).any(|index| self.word(index) == option)
    }

    /// Whether it only reads data.
    pub fn is_read(&self) -> bool {
        let (name, sub) = (self.word(0), self.word(1));
        READS.contains(&name.as_str())
            || READ_SUBCOMMANDS
                .iter()
                .any(|(command, subs)| *command == name && subs.contains(&sub.as_str()))
    }

    /// Why it should be confirmed before it runs, if it should.
    pub fn destructive(&self) -> Option<Destructive> {
        if self.is_read() {
            return None;
        }
        Some(match self.word(0).as_str() {
            "FLUSHALL" | "FLUSHDB" => Destructive::Truncate,
            "DEL" | "UNLINK" | "GETDEL" | "HDEL" | "HGETDEL" | "LPOP" | "RPOP" | "LMPOP"
            | "LREM" | "LTRIM" | "SPOP" | "SREM" | "ZPOPMAX" | "ZPOPMIN" | "ZMPOP" | "ZREM"
            | "ZREMRANGEBYLEX" | "ZREMRANGEBYRANK" | "ZREMRANGEBYSCORE" | "XDEL" | "XTRIM" => {
                Destructive::Delete
            }
            // A time in the past removes the key.
            "EXPIRE" | "PEXPIRE" | "EXPIREAT" | "PEXPIREAT"
                if matches!(self.word(2).parse::<i64>(), Ok(..=0)) =>
            {
                Destructive::Delete
            }
            // Overwrite whatever the destination holds.
            "RENAME" | "SDIFFSTORE" | "SINTERSTORE" | "SUNIONSTORE" | "ZDIFFSTORE"
            | "ZINTERSTORE" | "ZUNIONSTORE" | "ZRANGESTORE" | "BITOP" | "PFMERGE" => {
                Destructive::Replace
            }
            "COPY" | "RESTORE" | "MIGRATE" if self.has("REPLACE") => Destructive::Replace,
            "SORT" | "GEORADIUS" | "GEORADIUSBYMEMBER" if self.has("STORE") => Destructive::Replace,
            "GEOSEARCHSTORE" => Destructive::Replace,
            "FUNCTION" if matches!(self.word(1).as_str(), "DELETE" | "FLUSH" | "RESTORE") => {
                Destructive::Drop
            }
            "SCRIPT" if self.word(1) == "FLUSH" => Destructive::Drop,
            "XGROUP" if matches!(self.word(1).as_str(), "DESTROY" | "DELCONSUMER") => {
                Destructive::Drop
            }
            "EVAL" | "EVALSHA" | "FCALL" => Destructive::Script,
            "ACL" | "CLIENT" | "CLUSTER" | "CONFIG" | "DEBUG" | "FAILOVER" | "MODULE"
            | "REPLICAOF" | "SHUTDOWN" | "SLAVEOF" | "SWAPDB" => Destructive::Server,
            _ => return None,
        })
    }

    /// Refuses what the shared connection cannot run.
    pub(crate) fn check_supported(&self) -> Result<()> {
        let name = self.word(0);
        let blocking = matches!(name.as_str(), "XREAD" | "XREADGROUP") && self.has("BLOCK");
        let muting = name == "CLIENT" && matches!(self.word(1).as_str(), "REPLY" | "TRACKING");
        if blocking || muting || UNSUPPORTED.contains(&name.as_str()) {
            return Err(invalid("this command is not supported in the console"));
        }
        Ok(())
    }
}

fn split(line: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut args = Vec::new();
    let mut bytes = line.iter().copied().peekable();
    loop {
        while bytes.next_if(u8::is_ascii_whitespace).is_some() {}
        if bytes.peek().is_none() {
            return Some(args);
        }
        let mut arg = Vec::new();
        while let Some(byte) = bytes.next_if(|byte| !byte.is_ascii_whitespace()) {
            match byte {
                b'"' | b'\'' => {
                    quoted(&mut bytes, byte, &mut arg)?;
                    // A closing quote ends the argument.
                    if bytes.peek().is_some_and(|next| !next.is_ascii_whitespace()) {
                        return None;
                    }
                }
                _ => arg.push(byte),
            }
        }
        args.push(arg);
    }
}

// Reads up to the closing `quote`, or `None` if it is missing.
fn quoted(
    bytes: &mut std::iter::Peekable<impl Iterator<Item = u8>>,
    quote: u8,
    arg: &mut Vec<u8>,
) -> Option<()> {
    loop {
        match bytes.next()? {
            byte if byte == quote => return Some(()),
            b'\\' if quote == b'"' => arg.push(match bytes.next()? {
                b'n' => b'\n',
                b'r' => b'\r',
                b't' => b'\t',
                b'a' => 7,
                b'b' => 8,
                b'x' => {
                    let digit = |byte: u8| char::from(byte).to_digit(16);
                    let high = digit(bytes.next()?)?;
                    let low = digit(bytes.next()?)?;
                    u8::try_from(high * 16 + low).ok()?
                }
                other => other,
            }),
            // Single quotes only escape themselves.
            b'\\' if bytes.next_if_eq(&b'\'').is_some() => arg.push(b'\''),
            byte => arg.push(byte),
        }
    }
}

fn invalid(message: &str) -> Error {
    Error::InvalidInput {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use dbee_core::Destructive;

    use super::Command;

    #[test]
    fn splits_quotes_and_escapes() {
        let command = Command::parse(r#"  set "a b\n\x00\"" 'it\'s \n' "" pre"fix" "#).unwrap();
        let expected: [&[u8]; 5] = [b"set", b"a b\n\0\"", br"it's \n", b"", b"prefix"];
        assert_eq!(command.args(), expected);
        for line in ["", "  ", "get \"a", "get 'a'b", r#"get "\xZZ""#] {
            assert!(Command::parse(line).is_err(), "{line}");
        }
    }

    #[test]
    fn classifies_reads_and_destructive_commands() {
        let command = |line| Command::parse(line).unwrap();
        for line in [
            "get k",
            "CONFIG get maxmemory",
            "command",
            "xread streams s 0",
        ] {
            assert!(command(line).is_read(), "{line}");
        }
        for line in [
            "set k v",
            "config set a b",
            "eval x 0",
            "brandnew k",
            "sort k",
        ] {
            assert!(!command(line).is_read(), "{line}");
        }
        for (line, expected) in [
            ("flushall", Some(Destructive::Truncate)),
            ("DEL a b", Some(Destructive::Delete)),
            ("expire k -1", Some(Destructive::Delete)),
            ("expire k 10", None),
            ("rename a b", Some(Destructive::Replace)),
            ("copy a b replace", Some(Destructive::Replace)),
            ("copy a b", None),
            ("script flush", Some(Destructive::Drop)),
            ("eval x 0", Some(Destructive::Script)),
            ("shutdown", Some(Destructive::Server)),
            ("config set a b", Some(Destructive::Server)),
            ("set k v", None),
            ("get del", None),
        ] {
            assert_eq!(command(line).destructive(), expected, "{line}");
        }
        for line in [
            "select 1",
            "subscribe c",
            "xread block 0 streams s $",
            "client reply off",
        ] {
            assert!(command(line).check_supported().is_err(), "{line}");
        }
    }
}
