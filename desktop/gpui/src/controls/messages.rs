use crate::control::Reason;

impl Reason {
    pub fn message(self) -> &'static str {
        match self {
            Self::Locked => "Locked. Open a new private session.",
            Self::OutputLost => "Private output lost. Session closed.",
            Self::Revoked => "Access revoked. Pending content cleared.",
            Self::Expired => "Time expired. Start a fresh session.",
            Self::Invalid => "Invalid control request. No action taken.",
            Self::Busy => "Library busy. Request a fresh status when available.",
            Self::Unavailable => {
                "The library is unavailable. Check its status before trying again."
            }
            Self::Stale => "The project or review changed. Start again with current information.",
            Self::Denied => "Outside this session’s permissions.",
            Self::Missing => "No match. Check the name or goal number.",
            Self::Ambiguous => "Use one command at a time. Review the examples.",
            Self::Incomplete => "Use a short, complete value without credentials or private paths.",
            Self::Unchanged => "Already set. Nothing changed.",
            Self::Duplicate => "Already received. Nothing repeated.",
            Self::Unknown => {
                "Save outcome unknown. Reopen and check the last change before retrying."
            }
        }
    }
}
