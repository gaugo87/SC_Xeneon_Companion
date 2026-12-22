//! Classify the original launch independently of where the logs are now.
use super::{stamp, Channel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Live,
    Hotfix,
    Ptu,
}

impl Mode {
    pub(super) fn channel(self) -> Channel {
        match self {
            Self::Live | Self::Hotfix => Channel::Live,
            Self::Ptu => Channel::Ptu,
        }
    }
}

fn environment(value: &str) -> Option<Channel> {
    match value.to_ascii_lowercase().as_str() {
        "pub" | "live" => Some(Channel::Live),
        "ptu" => Some(Channel::Ptu),
        _ => None,
    }
}

// Read startup fields only. Never persist command lines or paths.
pub(super) fn classify(header: &[u8]) -> Option<Mode> {
    let (mut launch, mut tag, mut env, mut branch) = (None, None, None, None);
    for line in header.split(|b| *b == b'\n') {
        if stamp(line).is_none() {
            continue;
        }
        let payload = &line[26..];
        if let Some(value) = payload.strip_prefix(b" Executable: ") {
            let path = String::from_utf8_lossy(value);
            let folder = path.trim().rsplit(['\\', '/']).nth(2)?;
            launch = match folder.to_ascii_uppercase().as_str() {
                "HOTFIX" => Some(Mode::Hotfix),
                "LIVE" => Some(Mode::Live),
                "PTU" => Some(Mode::Ptu),
                "4.0_PREVIEW" => None,
                _ => return None,
            };
        } else if let Some(value) = payload.strip_prefix(b" [CIG] startupParams.szSystemCmdLine[") {
            let args = String::from_utf8_lossy(value);
            if let Some((_, rest)) = args.split_once(" -envtag ") {
                tag = Some(environment(
                    rest.split_whitespace().next()?.trim_matches('"'),
                )?);
            }
        } else if let Some(value) =
            payload.strip_prefix(b" [Notice] <Init> Process sc-client started (")
        {
            let init = String::from_utf8_lossy(value);
            if let Some((_, rest)) = init.split_once("Env: ") {
                env = Some(environment(rest.split(['-', ')', ' ']).next()?)?);
            }
        } else if let Some(value) = payload.strip_prefix(b" Branch: ") {
            branch = Some(String::from_utf8_lossy(value).trim().to_ascii_lowercase());
            break;
        }
    }
    let branch = branch?;
    if branch.is_empty() || (env.is_some() && tag.is_some() && env != tag) {
        return None;
    }
    let env = env.or(tag);
    if env == Some(Channel::Ptu) {
        return Some(Mode::Ptu);
    }
    if launch == Some(Mode::Ptu) || branch == "ptu" || branch.ends_with("-ptu") {
        return if env.is_none() { Some(Mode::Ptu) } else { None };
    }
    if launch == Some(Mode::Hotfix) || branch == "hotfix" || branch.ends_with("-hotfix") {
        return Some(Mode::Hotfix);
    }
    (env == Some(Channel::Live) || launch == Some(Mode::Live)).then_some(Mode::Live)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classify_the_launch_not_the_archive_folder() {
        let at = "<2026-03-01T10:00:00.001Z>";
        for (dir, tag, env, branch, expected) in [
            ("LIVE", "PUB", "pub", "sc-alpha-4.8.0", Some(Mode::Live)),
            (
                "LIVE",
                "PUB",
                "pub",
                "sc-alpha-4.8.0-hotfix",
                Some(Mode::Hotfix),
            ),
            ("HOTFIX", "PUB", "pub", "sc-alpha-4.0.1", Some(Mode::Hotfix)),
            ("PTU", "PTU", "ptu", "sc-alpha-4.8.0", Some(Mode::Ptu)),
            (
                "LIVE",
                "PTU",
                "ptu",
                "sc-alpha-4.8.0-hotfix",
                Some(Mode::Ptu),
            ),
            ("HOTFIX", "PTU", "pub", "sc-alpha-4.8.0", None),
            ("PTU", "PUB", "pub", "sc-alpha-4.8.0", None),
            ("EPTU", "PTU", "ptu", "sc-alpha-4.8.0", None),
        ] {
            let log = format!("{at} Executable: D:\\SC\\{dir}\\Bin64\\StarCitizen.exe\r\n{at} [CIG] startupParams.szSystemCmdLine[game -envtag {tag} --other]\r\n{at} [Notice] <Init> Process sc-client started (Local: id. Env: {env}-sc-alpha-1).\r\n{at} Branch: {branch}\r\n");
            assert_eq!(classify(log.as_bytes()), expected, "{dir} {branch}");
        }
        assert_eq!(classify(b"unrelated message about HOTFIX"), None);
    }
}
