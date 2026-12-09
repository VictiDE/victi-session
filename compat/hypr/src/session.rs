//! The session's own words in what a Hyprland shell starts: the commands
//! with which such a shell locks, leaves the session or turns the machine
//! off (`hyprlock`, `loginctl terminate-user`, `systemctl poweroff`,
//! `hyprctl dispatch exit`…), read out of an `exec` and turned into
//! VictiDE's orders (`victi-shell msg session …`).
//!
//! Run as they are on VictiDE they do the wrong thing or nothing: limen
//! lets only victi-lock lock, so `hyprlock` cannot; `loginctl
//! terminate-user` ends a display manager's own helper with the session
//! (SDDM then shows no login screen); `hyprctl dispatch exit` has no
//! Hyprland to leave. Hyprland runs them at once: the shell that asks has
//! asked the person already, so the orders are `now` (no second question:
//! `session ACTION now`, victi-shell's control.rs); a lock is a lock.

/// What a command started with `exec` asks of the session, if it is one of
/// those ways and nothing else: the orders for `victi-shell msg`, in turn
/// (`hyprlock & sleep 1 && systemctl suspend`: lock, then suspend). A
/// command that does anything more is left to run as it is.
pub fn orders(cmd: &str) -> Option<Vec<Vec<String>>> {
    let mut out = Vec::new();
    for words in segments(cmd)? {
        out.extend(segment(&words)?);
    }
    (!out.is_empty()).then_some(out)
}

fn order(action: &str) -> Vec<Vec<String>> {
    let mut w = vec!["session".to_owned(), action.to_owned()];
    if action != "lock" {
        w.push("now".to_owned());
    }
    vec![w]
}

/// One simple command's orders: none for a part that changes nothing
/// (`export PATH=…`, `pidof hyprlock`, `sleep 1`). `None`: something else.
fn segment(words: &[String]) -> Option<Vec<Vec<String>>> {
    let mut w: &[String] = words;
    // What only sets up the command: `VAR=value`, `env`, `exec`, `setsid`,
    // `nohup`.
    loop {
        match w.first().map(String::as_str) {
            Some(x) if is_assignment(x) => w = &w[1..],
            Some("env" | "exec" | "nohup" | "command") => w = &w[1..],
            Some("setsid") => {
                w = &w[1..];
                while w.first().is_some_and(|a| a.starts_with('-')) {
                    w = &w[1..];
                }
            }
            _ => break,
        }
    }
    let Some(first) = w.first() else {
        return Some(Vec::new());
    };
    let program = first.rsplit('/').next().unwrap_or(first);
    let args = &w[1..];
    // Arguments that are not options.
    let plain: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| !a.starts_with('-'))
        .collect();
    Some(match program {
        "export" | "true" | ":" => Vec::new(),
        "sleep"
            if plain.len() == 1 && plain[0].trim_end_matches(['s', 'm']).parse::<f64>().is_ok() =>
        {
            Vec::new()
        }
        // A check whether the lock already runs (`pidof hyprlock || hyprlock`).
        "pidof" | "pgrep" if plain.len() == 1 && plain[0] == "hyprlock" => Vec::new(),
        "hyprlock" => order("lock"),
        "loginctl" => match plain.first().copied()? {
            "lock-session" | "lock-sessions" => order("lock"),
            // This session or this user's, and no other's: another
            // session or user is left to loginctl (and polkit).
            "terminate-user" if plain[1..].iter().all(|a| this_user(a)) => order("logout"),
            "terminate-session" if plain[1..].iter().all(|a| this_session(a)) => order("logout"),
            v @ ("poweroff" | "reboot" | "suspend" | "hibernate") => order(v),
            _ => return None,
        },
        "systemctl" => {
            // The user manager's units are not the machine's.
            if args.iter().any(|a| a == "--user") {
                return None;
            }
            match plain.as_slice() {
                [v @ ("poweroff" | "reboot" | "suspend" | "hibernate")] => order(v),
                _ => return None,
            }
        }
        "hyprctl" => match plain.as_slice() {
            ["dispatch", "exit"] | ["dispatch", "hl.dsp.exit()"] => order("logout"),
            _ => return None,
        },
        // The session as uwsm runs it.
        "uwsm" if plain.as_slice() == ["stop"] => order("logout"),
        // `sh -c '…'`: what it runs.
        "sh" | "bash" | "dash" if args.len() == 2 && args[0] == "-c" => orders(&args[1])?,
        _ => return None,
    })
}

/// A `loginctl terminate-user` argument naming the user who runs this.
fn this_user(a: &str) -> bool {
    matches!(a, "" | "$USER" | "${USER}" | "$LOGNAME" | "${LOGNAME}")
        || ["USER", "LOGNAME"]
            .iter()
            .any(|v| std::env::var(v).is_ok_and(|me| !me.is_empty() && me == a))
}

/// A `loginctl terminate-session` argument naming this session.
fn this_session(a: &str) -> bool {
    matches!(
        a,
        "" | "self" | "auto" | "$XDG_SESSION_ID" | "${XDG_SESSION_ID}"
    ) || std::env::var("XDG_SESSION_ID").is_ok_and(|me| !me.is_empty() && me == a)
}

fn is_assignment(w: &str) -> bool {
    w.split_once('=').is_some_and(|(k, _)| {
        !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// The simple commands of a shell line, each as its words (quotes taken
/// off; `;`, `&&`, `||`, `|`, `&` and new lines between them). `None`: a
/// line this reading does not follow (`$(…)`, backquotes, an unclosed
/// quote, redirections, braces): never one of the session's.
fn segments(cmd: &str) -> Option<Vec<Vec<String>>> {
    let mut all = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = cmd.chars().peekable();
    let end_word = |words: &mut Vec<String>, word: &mut String, in_word: &mut bool| {
        if *in_word {
            words.push(std::mem::take(word));
            *in_word = false;
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                loop {
                    match chars.next()? {
                        '\'' => break,
                        x => word.push(x),
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            x @ ('"' | '\\' | '$' | '`') => word.push(x),
                            '\n' => {}
                            x => {
                                word.push('\\');
                                word.push(x);
                            }
                        },
                        '`' => return None,
                        '$' if chars.peek() == Some(&'(') => return None,
                        x => word.push(x),
                    }
                }
            }
            '\\' => {
                in_word = true;
                match chars.next()? {
                    '\n' => {}
                    x => word.push(x),
                }
            }
            ';' | '&' | '|' | '\n' => {
                end_word(&mut words, &mut word, &mut in_word);
                if matches!(c, '&' | '|') && chars.peek() == Some(&c) {
                    chars.next();
                }
                if !words.is_empty() {
                    all.push(std::mem::take(&mut words));
                }
            }
            '`' | '(' | ')' | '{' | '}' | '<' | '>' => return None,
            '$' if chars.peek() == Some(&'(') => return None,
            c if c.is_whitespace() => end_word(&mut words, &mut word, &mut in_word),
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    end_word(&mut words, &mut word, &mut in_word);
    if !words.is_empty() {
        all.push(words);
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::orders;

    fn said(cmd: &str) -> Option<Vec<String>> {
        orders(cmd).map(|o| o.into_iter().map(|w| w.join(" ")).collect())
    }

    #[test]
    fn each_word_of_the_session() {
        let table: &[(&str, &[&str])] = &[
            ("hyprlock", &["session lock"]),
            ("hyprlock --immediate", &["session lock"]),
            ("pidof hyprlock || hyprlock", &["session lock"]),
            ("pgrep -x hyprlock >/dev/null || hyprlock", &[]),
            ("loginctl lock-session", &["session lock"]),
            ("loginctl terminate-user \"\"", &["session logout now"]),
            ("loginctl terminate-user $USER", &["session logout now"]),
            (
                "loginctl terminate-session \"$XDG_SESSION_ID\"",
                &["session logout now"],
            ),
            ("loginctl terminate-session self", &["session logout now"]),
            ("loginctl terminate-session", &["session logout now"]),
            ("loginctl poweroff", &["session poweroff now"]),
            ("systemctl poweroff", &["session poweroff now"]),
            ("systemctl reboot", &["session reboot now"]),
            ("systemctl suspend", &["session suspend now"]),
            ("systemctl hibernate", &["session hibernate now"]),
            ("systemctl -i poweroff", &["session poweroff now"]),
            (
                "/usr/bin/systemctl reboot --check-inhibitors=no",
                &["session reboot now"],
            ),
            ("hyprctl dispatch exit", &["session logout now"]),
            ("hyprctl dispatch 'hl.dsp.exit()'", &["session logout now"]),
            ("uwsm stop", &["session logout now"]),
            (
                "export PATH=\"$HOME/.local/bin:$PATH\"; systemctl poweroff",
                &["session poweroff now"],
            ),
            ("setsid -f systemctl suspend", &["session suspend now"]),
            (
                "sh -c 'loginctl terminate-user \"\"'",
                &["session logout now"],
            ),
            (
                "sh -c 'hyprlock; systemctl suspend'",
                &["session lock", "session suspend now"],
            ),
            (
                "hyprlock & sleep 1 && systemctl suspend",
                &["session lock", "session suspend now"],
            ),
        ];
        for (cmd, want) in table {
            let got = said(cmd);
            if want.is_empty() {
                assert_eq!(got, None, "{cmd}");
            } else {
                let want: Vec<String> = want.iter().map(|w| w.to_string()).collect();
                assert_eq!(got, Some(want), "{cmd}");
            }
        }
    }

    #[test]
    fn anything_else_runs_as_it_is() {
        for cmd in [
            "foot",
            "firefox --new-window",
            // Another session or user, or a signal: loginctl's own.
            "loginctl terminate-session c999999",
            "loginctl terminate-user someone-else",
            "loginctl kill-session self",
            "loginctl kill-user \"\" --signal=SIGUSR1",
            "systemctl --user restart pipewire",
            "systemctl --user stop hypridle.service",
            "systemctl status",
            "systemctl suspend; foot",
            "loginctl list-sessions",
            "hyprctl dispatch workspace 2",
            "hyprctl reload",
            "notify-send hi && systemctl reboot",
            "systemctl $(echo poweroff)",
            "systemctl poweroff > /dev/null",
            "",
            "export PATH=/x",
            "\"unclosed",
        ] {
            assert_eq!(said(cmd), None, "{cmd}");
        }
    }
}
