use jiff::tz::TimeZone;

#[derive(Debug, Clone)]
pub struct SutraSettings {
    pub timezone: TimeZone,
}

impl Default for SutraSettings {
    fn default() -> Self {
        Self {
            timezone: TimeZone::system(),
        }
    }
}
