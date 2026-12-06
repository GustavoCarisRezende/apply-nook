//! Draft content of a resume revision: ordered sections of selected profile items.

use crate::error::{CoreError, Result};
use crate::profile::{ProfileItemKind, Profile, SourceRef};
use crate::str_enum;
use serde::{Deserialize, Serialize};

str_enum! {
    /// A section of the resume, in the order chosen by the person.
    pub enum ResumeSection {
        Experience => "experience",
        Projects => "projects",
        Skills => "skills",
        Education => "education",
        Languages => "languages",
        Certifications => "certifications",
        Volunteer => "volunteer",
    }
}

impl ResumeSection {
    /// Default order of a new resume.
    pub const DEFAULT_ORDER: [ResumeSection; 5] = [
        ResumeSection::Experience,
        ResumeSection::Projects,
        ResumeSection::Skills,
        ResumeSection::Education,
        ResumeSection::Languages,
    ];

    /// Kind of profile item that this section holds.
    pub fn item_kind(self) -> ProfileItemKind {
        match self {
            ResumeSection::Experience => ProfileItemKind::Experience,
            ResumeSection::Projects => ProfileItemKind::Project,
            ResumeSection::Skills => ProfileItemKind::Skill,
            ResumeSection::Education => ProfileItemKind::Education,
            ResumeSection::Languages => ProfileItemKind::Language,
            ResumeSection::Certifications => ProfileItemKind::Certification,
            ResumeSection::Volunteer => ProfileItemKind::Volunteer,
        }
    }

    /// Matching PDF section kind.
    pub fn doc_kind(self) -> apply_nook_pdf_model::SectionKind {
        use apply_nook_pdf_model::SectionKind as K;
        match self {
            ResumeSection::Experience => K::Experience,
            ResumeSection::Projects => K::Projects,
            ResumeSection::Skills => K::Skills,
            ResumeSection::Education => K::Education,
            ResumeSection::Languages => K::Languages,
            ResumeSection::Certifications => K::Certifications,
            ResumeSection::Volunteer => K::Volunteer,
        }
    }
}

str_enum! {
    /// Resume layout. The MVP has a single one-column layout ("Clássico").
    pub enum Layout {
        Classic => "classic",
    }
}

/// Which contact data enter the resume. Name and headline always do.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactSelection {
    pub email: bool,
    pub phone: bool,
    pub location: bool,
    /// Selected profile links, in order.
    pub link_ids: Vec<String>,
}

/// One selected profile item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftItem {
    /// Profile item of origin.
    pub source: SourceRef,
    /// Profile revision of the source when the draft was saved (filled by the core).
    #[serde(default)]
    pub source_revision: i64,
    /// Text adjusted for this version ("Texto ajustado"): bullets of an experience
    /// (one per line) or description of a project. `None` = profile text.
    #[serde(default)]
    pub adjusted_text: Option<String>,
}

impl DraftItem {
    /// Item that uses the profile text.
    pub fn new(kind: ProfileItemKind, id: impl Into<String>) -> Self {
        DraftItem {
            source: SourceRef::new(kind, id),
            source_revision: 0,
            adjusted_text: None,
        }
    }
}

/// A section with its selected items, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftSection {
    pub kind: ResumeSection,
    pub items: Vec<DraftItem>,
}

/// Editable content of a revision.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftContent {
    pub contact: ContactSelection,
    /// Sections in resume order (empty sections may be kept to preserve the order).
    pub sections: Vec<DraftSection>,
}

impl DraftContent {
    /// Empty content with the default section order and every contact field selected.
    pub fn empty_default() -> Self {
        DraftContent {
            contact: ContactSelection {
                email: true,
                phone: true,
                location: true,
                link_ids: Vec::new(),
            },
            sections: ResumeSection::DEFAULT_ORDER
                .iter()
                .map(|k| DraftSection {
                    kind: *k,
                    items: Vec::new(),
                })
                .collect(),
        }
    }

    /// Every selected item.
    pub fn items(&self) -> impl Iterator<Item = &DraftItem> {
        self.sections.iter().flat_map(|s| s.items.iter())
    }

    /// Number of selected items (contact excluded).
    pub fn item_count(&self) -> usize {
        self.items().count()
    }

    /// Selected items of one kind.
    pub fn ids_of(&self, kind: ProfileItemKind) -> Vec<String> {
        self.items()
            .filter(|i| i.source.kind == kind)
            .map(|i| i.source.id.clone())
            .collect()
    }

    /// True when at least one experience or project is selected.
    pub fn has_experience_or_project(&self) -> bool {
        self.items()
            .any(|i| matches!(i.source.kind, ProfileItemKind::Experience | ProfileItemKind::Project))
    }

    /// Every profile source used by this content (identity always included).
    pub fn sources(&self) -> Vec<SourceRef> {
        let mut out = vec![SourceRef::new(ProfileItemKind::Identity, crate::profile::IDENTITY_ID)];
        out.extend(
            self.contact
                .link_ids
                .iter()
                .map(|id| SourceRef::new(ProfileItemKind::Link, id.clone())),
        );
        out.extend(self.items().map(|i| i.source.clone()));
        out
    }

    /// Checks section/item kinds and that every source exists; refreshes
    /// `source_revision` from the profile and drops adjusted texts equal to the profile.
    pub(crate) fn normalized(mut self, profile: &Profile) -> Result<DraftContent> {
        let mut seen = std::collections::HashSet::new();
        self.sections.retain(|s| seen.insert(s.kind));
        for id in &self.contact.link_ids {
            if !profile.links.iter().any(|l| &l.id == id) {
                return Err(CoreError::not_found("link", id.clone()));
            }
        }
        for section in &mut self.sections {
            let mut seen_items = std::collections::HashSet::new();
            section.items.retain(|i| seen_items.insert(i.source.id.clone()));
            for item in &mut section.items {
                if item.source.kind != section.kind.item_kind() {
                    return Err(CoreError::invalid("sections"));
                }
                item.source_revision = profile
                    .revision_of(&item.source)
                    .ok_or_else(|| CoreError::not_found("profile item", item.source.id.clone()))?;
                item.adjusted_text = crate::util::clean_opt(item.adjusted_text.take())
                    .filter(|t| Some(t.as_str()) != profile_text(profile, &item.source).as_deref());
            }
        }
        Ok(self)
    }
}

/// Text of the profile that an adjusted text replaces (bullets joined by newlines for
/// experiences, description for projects).
pub fn profile_text(profile: &Profile, source: &SourceRef) -> Option<String> {
    match source.kind {
        ProfileItemKind::Experience => profile.experience(&source.id).map(|e| e.bullets.join("\n")),
        ProfileItemKind::Project => profile.project(&source.id).and_then(|p| p.description.clone()),
        _ => None,
    }
}
