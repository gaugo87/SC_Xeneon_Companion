//! Additional Journal entries only. Never dispatch these to the overlay.
use super::stamp;

const ADDED: &[u8] = b" [Notice] <SHUDEvent_OnNotification> Added notification \"";

#[derive(Default)]
pub(super) struct Reader {
    pending: Option<(u64, String, String)>,
}

// The HUD also logs queue snapshots and fade/remove steps. Only count the
// original addition. Its second line has a timestamp but no [Notice] tag.
impl Reader {
    pub(super) fn pending_offset(&self) -> Option<u64> {
        self.pending.as_ref().map(|p| p.0)
    }

    pub(super) fn read(
        &mut self,
        line: &[u8],
        offset: u64,
    ) -> Option<(String, &'static str, String)> {
        let pending = self.pending.take();
        let raw = line.get(26..)?;
        if let Some(raw) = raw.strip_prefix(ADDED) {
            let msg = std::str::from_utf8(raw).ok()?.trim_end();
            if let Some(label) = queued(msg) {
                let (kind, title) = activity(clean(label), "")?;
                return Some((stamp(line)?.into(), kind, title));
            } else {
                if msg.len() <= 256 && !msg.contains("\" [") {
                    self.pending = Some((offset, stamp(line)?.into(), msg.into()));
                }
                return None;
            }
        }
        // The very next line can have a slightly later timestamp. Keep the
        // first one and require the queue trailer on an untagged continuation.
        let (_, at, heading) = pending?;
        stamp(line)?;
        if raw.starts_with(b" [Notice]")
            || raw.starts_with(b" [Error]")
            || raw.starts_with(b" [Warning]")
        {
            return None;
        }
        // Some builds emit broken UTF-8 for the party launch participant.
        // Preserve the known event without displaying corrupt player names.
        let detail = String::from_utf8_lossy(raw.strip_prefix(b" ")?);
        let (kind, title) = activity(clean(&heading), clean(queued(&detail)?))?;
        Some((at, kind, title))
    }
}

fn queued(s: &str) -> Option<&str> {
    let (label, tail) = s.rsplit_once("\" [")?;
    tail.split_once("] to queue.")?.0.parse::<u32>().ok()?;
    Some(label)
}

fn clean(s: &str) -> &str {
    s.trim().trim_end_matches(':').trim_end()
}

fn name(s: &str) -> &str {
    let s = s.trim();
    if s.len() > 128 || s.contains(['\u{fffd}', '<', '>']) || s.chars().any(char::is_control) {
        return "";
    }
    s
}

fn activity(header: &str, body: &str) -> Option<(&'static str, String)> {
    let (kind, subject) = if let Some(value) = header.strip_prefix("Fined ") {
        let (amount, unit) = value.split_once(' ')?;
        if !matches!(unit, "UEC" | "aUEC")
            || !amount.bytes().all(|c| c.is_ascii_digit())
            || amount.parse::<u64>().ok()? == 0
        {
            return None;
        }
        ("fine", value)
    } else if let Some((attacker, offense)) = header.rsplit_once(" committed ") {
        if attacker.contains(':') {
            return None;
        }
        let kind = match offense {
            "Grievous Bodily Harm against you" => "grievous_harm",
            "Homicide against you" => "homicide",
            _ => return None,
        };
        (
            kind,
            attacker.strip_prefix("Party member ").unwrap_or(attacker),
        )
    } else {
        let detail = body.trim_end_matches('.');
        match header {
            "Party" => {
                if let Some(who) = detail.strip_suffix(" connected") {
                    ("party_online", who)
                } else if let Some(who) = detail.strip_suffix(" disconnected") {
                    ("party_offline", who)
                } else {
                    ("party", "")
                }
            }
            "New Member Joined" | "Member Left" => {
                let join = header == "New Member Joined";
                let action = if join {
                    " has joined the "
                } else {
                    " has left the "
                };
                let (who, where_to) = detail.split_once(action).unwrap_or_default();
                if let Some(ch) = where_to
                    .strip_prefix("channel '")
                    .and_then(|s| s.strip_suffix('\''))
                {
                    let kind = if join {
                        "channel_member_joined"
                    } else {
                        "channel_member_left"
                    };
                    let parts = [name(who), name(ch)];
                    return Some((
                        kind,
                        parts
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" · "),
                    ));
                }
                (if join { "member_joined" } else { "member_left" }, who)
            }
            "New Party Leader" => (
                "party_leader",
                detail.strip_suffix(" is now party leader").unwrap_or(""),
            ),
            "You have left the party." => ("party_left", ""),
            "You have been kicked from the party." => ("party_kicked", ""),
            "Party Disbanded" => ("party_disbanded", ""),
            "Invitation Declined" => (
                "invite_declined",
                detail
                    .strip_suffix(" has declined invitation to group")
                    .unwrap_or(""),
            ),
            "Invite Expired" => (
                "invite_expired",
                detail
                    .strip_prefix("The invitation you sent to ")
                    .and_then(|s| s.strip_suffix(" has timed out"))
                    .unwrap_or(""),
            ),
            "Party Launch" => {
                if let Some(who) = detail.strip_prefix("Join queue canceled by party leader ") {
                    ("launch_cancelled", who)
                } else {
                    (
                        "party_launch",
                        detail
                            .strip_prefix("Initiated by party leader ")
                            .unwrap_or(""),
                    )
                }
            }
            "Party Launch Accepted" => ("launch_accepted", detail),
            "Joining Session Failed" => ("join_failed", body),
            "Friend Added" => ("friend_added", detail),
            "Incoming call" => ("incoming_call", detail),
            _ => return None,
        }
    };
    Some((kind, name(subject).to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incidents_are_not_generic_hud_or_wallet_messages() {
        for (header, expected, who) in [
            ("Fined 20000 UEC", "fine", "20000 UEC"),
            ("Fined 500 aUEC", "fine", "500 aUEC"),
            (
                "Pilot_1 committed Grievous Bodily Harm against you",
                "grievous_harm",
                "Pilot_1",
            ),
            (
                "Party member Pilot_1 committed Homicide against you",
                "homicide",
                "Pilot_1",
            ),
        ] {
            assert_eq!(activity(header, ""), Some((expected, who.to_string())));
        }
        for header in [
            "Fined -1 UEC",
            "Fined 20000",
            "Fined 50 USD",
            "Contract Available",
            "Pilot committed Aggravated Assault against you",
            "Pilot committed Homicide against Alex",
            "Contract Accepted: Pilot committed Homicide against you",
            "Injury Detected",
        ] {
            assert_eq!(activity(header, ""), None);
        }
    }

    #[test]
    fn party_session_and_channel_actions_keep_their_own_subject() {
        for (head, detail, kind, subject) in [
            ("Party", "", "party", ""),
            ("Party", "Pilot connected.", "party_online", "Pilot"),
            ("Party", "Pilot disconnected.", "party_offline", "Pilot"),
            (
                "New Member Joined",
                "Pilot has joined the party.",
                "member_joined",
                "Pilot",
            ),
            (
                "Member Left",
                "Pilot has left the party.",
                "member_left",
                "Pilot",
            ),
            (
                "New Party Leader",
                "Pilot is now party leader.",
                "party_leader",
                "Pilot",
            ),
            ("You have left the party.", "", "party_left", ""),
            (
                "You have been kicked from the party.",
                "",
                "party_kicked",
                "",
            ),
            ("Party Disbanded", "", "party_disbanded", ""),
            (
                "Invitation Declined",
                "Pilot has declined invitation to group.",
                "invite_declined",
                "Pilot",
            ),
            (
                "Invite Expired",
                "The invitation you sent to Pilot has timed out.",
                "invite_expired",
                "Pilot",
            ),
            (
                "Party Launch",
                "Initiated by party leader Pilot",
                "party_launch",
                "Pilot",
            ),
            (
                "Party Launch",
                "Join queue canceled by party leader Pilot",
                "launch_cancelled",
                "Pilot",
            ),
            ("Party Launch Accepted", "Pilot", "launch_accepted", "Pilot"),
            (
                "Joining Session Failed",
                "Unavailable",
                "join_failed",
                "Unavailable",
            ),
            ("Incoming call", "Pilot", "incoming_call", "Pilot"),
            ("Friend Added", "Pilot", "friend_added", "Pilot"),
            (
                "New Member Joined",
                "Pilot has joined the channel 'Crew'.",
                "channel_member_joined",
                "Pilot · Crew",
            ),
            (
                "Member Left",
                "Pilot has left the channel 'Crew'.",
                "channel_member_left",
                "Pilot · Crew",
            ),
        ] {
            assert_eq!(
                activity(head, detail),
                Some((kind, subject.into())),
                "{head}"
            );
        }
    }

    #[test]
    fn ignore_own_channel_changes() {
        assert_eq!(activity("You have joined channel 'Crew'.", ""), None);
        assert_eq!(activity("You have left the channel 'Crew'.", ""), None);
    }

    #[test]
    fn ignore_fades_and_unrelated_continuations() {
        let mut reader = Reader::default();
        let start = "<2026-01-02T03:04:05.001Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Party Launch Accepted:\n";
        assert!(reader.read(start.as_bytes(), 10).is_none());
        assert_eq!(reader.pending_offset(), Some(10));
        let replay =
            start.replace("Added notification", "UpdateNotificationItem") + "\" [3] to queue.";
        assert!(reader.read(replay.as_bytes(), 40).is_none());
        assert!(reader.pending_offset().is_none());
        reader.read(start.as_bytes(), 100);
        let broken = b"<2026-01-02T03:04:05.002Z> P\xfflot\" [3] to queue.\r\n";
        assert_eq!(
            reader.read(broken, 125),
            Some((
                "2026-01-02T03:04:05.001Z".into(),
                "launch_accepted",
                String::new()
            ))
        );
    }
}
