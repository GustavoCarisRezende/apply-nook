//! Domain types shared by several services.

use crate::str_enum;
use serde::{Deserialize, Serialize};

str_enum! {
    /// Overall status of an application (`Saved → Preparing → Sent → InProcess → Offer → Closed`).
    pub enum ApplicationStatus {
        Saved => "saved",
        Preparing => "preparing",
        Sent => "sent",
        InProcess => "in_process",
        Offer => "offer",
        Closed => "closed",
    }
}

impl ApplicationStatus {
    /// Statuses shown in the home pie chart (active ones, `Closed` excluded).
    pub const ACTIVE: [ApplicationStatus; 5] = [
        ApplicationStatus::Saved,
        ApplicationStatus::Preparing,
        ApplicationStatus::Sent,
        ApplicationStatus::InProcess,
        ApplicationStatus::Offer,
    ];

    /// True for every status except `Closed`.
    pub fn is_open(self) -> bool {
        self != ApplicationStatus::Closed
    }

    /// True for statuses that a presumed submission moves to `Sent`.
    pub fn is_before_sent(self) -> bool {
        matches!(self, ApplicationStatus::Saved | ApplicationStatus::Preparing)
    }
}

str_enum! {
    /// Why an application was closed.
    pub enum CloseReason {
        Rejected => "rejected",
        Withdrawn => "withdrawn",
        PositionCancelled => "position_cancelled",
        OfferAccepted => "offer_accepted",
        OfferDeclined => "offer_declined",
        Other => "other",
    }
}

str_enum! {
    /// Work arrangement of the position.
    pub enum WorkMode {
        Remote => "remote",
        Hybrid => "hybrid",
        OnSite => "on_site",
    }
}

str_enum! {
    /// Language of a job description or resume.
    pub enum Lang {
        PtBr => "pt-BR",
        EnUs => "en-US",
    }
}

impl Lang {
    /// Converts to the comparator language.
    pub fn to_ats(self) -> apply_nook_ats::Lang {
        match self {
            Lang::PtBr => apply_nook_ats::Lang::PtBr,
            Lang::EnUs => apply_nook_ats::Lang::EnUs,
        }
    }

    /// Converts from the comparator language.
    pub fn from_ats(lang: apply_nook_ats::Lang) -> Self {
        match lang {
            apply_nook_ats::Lang::PtBr => Lang::PtBr,
            apply_nook_ats::Lang::EnUs => Lang::EnUs,
        }
    }

    /// Converts to the PDF document language.
    pub fn to_doc(self) -> apply_nook_pdf_model::DocLang {
        match self {
            Lang::PtBr => apply_nook_pdf_model::DocLang::PtBr,
            Lang::EnUs => apply_nook_pdf_model::DocLang::EnUs,
        }
    }
}

/// Who performed an operation. Stored as JSON with every historical record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Origin {
    /// The person, through the desktop interface.
    Ui,
    /// An MCP client acting through an authorised connection.
    Mcp {
        connection_id: String,
        client_name: String,
    },
    /// The background service (queue processing) without a specific connection.
    Service,
}

impl Origin {
    /// MCP connection id, when the origin is an MCP client.
    pub fn connection_id(&self) -> Option<&str> {
        match self {
            Origin::Mcp { connection_id, .. } => Some(connection_id),
            _ => None,
        }
    }

    /// True for MCP origins.
    pub fn is_mcp(&self) -> bool {
        matches!(self, Origin::Mcp { .. })
    }
}

/// Month precision date used by experiences (`YYYY-MM`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct YearMonth {
    /// Calendar year.
    pub year: i32,
    /// Month 1..=12.
    pub month: u32,
}

impl YearMonth {
    /// Builds a validated year-month.
    pub fn new(year: i32, month: u32) -> Option<Self> {
        ((1..=12).contains(&month) && (1900..=2200).contains(&year)).then_some(YearMonth { year, month })
    }

    /// Year-month of a calendar date.
    pub fn of(date: chrono::NaiveDate) -> Self {
        use chrono::Datelike;
        YearMonth {
            year: date.year(),
            month: date.month(),
        }
    }

    /// Number of months from `self` to `other` (inclusive of both ends).
    pub fn months_through(self, other: YearMonth) -> i32 {
        (other.year - self.year) * 12 + other.month as i32 - self.month as i32 + 1
    }
}

impl std::fmt::Display for YearMonth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

impl std::str::FromStr for YearMonth {
    type Err = crate::CoreError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (y, m) = s.split_once('-').ok_or_else(|| crate::CoreError::invalid("month"))?;
        let year = y.parse().map_err(|_| crate::CoreError::invalid("month"))?;
        let month = m.parse().map_err(|_| crate::CoreError::invalid("month"))?;
        YearMonth::new(year, month).ok_or_else(|| crate::CoreError::invalid("month"))
    }
}

impl TryFrom<String> for YearMonth {
    type Error = crate::CoreError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl From<YearMonth> for String {
    fn from(v: YearMonth) -> String {
        v.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_round_trips_as_tagged_json() {
        let o = Origin::Mcp {
            connection_id: "c1".into(),
            client_name: "Claude Desktop".into(),
        };
        let s = serde_json::to_string(&o).unwrap();
        assert!(s.contains("\"kind\":\"mcp\""));
        assert_eq!(serde_json::from_str::<Origin>(&s).unwrap(), o);
    }

    #[test]
    fn year_month_parses_and_counts() {
        let a: YearMonth = "2022-03".parse().unwrap();
        let b: YearMonth = "2024-02".parse().unwrap();
        assert_eq!(a.months_through(b), 24);
        assert!("2022-13".parse::<YearMonth>().is_err());
    }

    #[test]
    fn status_codes_are_stable() {
        assert_eq!(ApplicationStatus::InProcess.as_str(), "in_process");
        assert_eq!("offer".parse::<ApplicationStatus>().unwrap(), ApplicationStatus::Offer);
    }
}
