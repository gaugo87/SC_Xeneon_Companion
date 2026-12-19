//! Current Game.log only. Never persist a diagnosis, a player name, or a raw line.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Injuries {
    pub tiers: [u8; 6],
    pub session: String,
}

const PARTS: [(&str, &str); 6] = [
    ("Head", "head"),
    ("Torso", "torso"),
    ("Left arm", "leftArm"),
    ("Right arm", "rightArm"),
    ("Left leg", "leftLeg"),
    ("Right leg", "rightLeg"),
];

impl Injuries {
    pub fn observe(&mut self, message: &str) {
        if let Some(title) =
            message.strip_prefix("<SHUDEvent_OnNotification> Added notification \"")
        {
            let Some((severity, detail)) = title.split_once(" Injury Detected - ") else {
                return;
            };
            let Some((limb, tier)) = detail.split_once(" - Tier ") else {
                return;
            };
            let level = match severity {
                "Minor" => 3,
                "Moderate" => 2,
                "Severe" => 1,
                _ => return,
            };
            if !tier.starts_with(&format!("{level} Treatment Required")) {
                return;
            }
            if let Some(index) = PARTS
                .iter()
                .position(|(name, _)| limb.eq_ignore_ascii_case(name))
            {
                self.tiers[index] = level;
            }
        } else if message.starts_with("<MED BED HEAL>") && message.contains("surgery event Success")
        {
            for (index, (_, key)) in PARTS.iter().enumerate() {
                if message.contains(&format!("{key}: true")) {
                    self.tiers[index] = 0;
                }
            }
        } else if message.starts_with("<[EASpawn] ScheduleRespawn>")
            || message.starts_with("<Join PU>")
        {
            self.tiers = [0; 6];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_observed_injuries_and_successful_treatment() {
        let mut i = Injuries::default();
        for msg in [
            "Moderate Injury Detected - Right arm - Tier 2 Treatment Required",
            "Severe Injury Detected - Left leg - Tier 1 Treatment Required",
            "Minor Injury Detected - Head - Tier 3 Treatment Required",
            "Minor Injury Detected - Torso - Tier 1 Treatment Required",
        ] {
            i.observe(&format!(
                "<SHUDEvent_OnNotification> Added notification \"{msg}\""
            ));
        }
        assert_eq!(i.tiers, [3, 0, 0, 2, 1, 0]);
        i.observe("<MED BED HEAL> surgery event Failed head: true");
        i.observe("<MED BED HEAL> surgery event Success head: false rightArm: true");
        assert_eq!(i.tiers, [3, 0, 0, 0, 1, 0]);
        i.observe("<[EASpawn] ScheduleRespawn>");
        assert_eq!(i.tiers, [0; 6]);
    }
}
