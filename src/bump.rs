//! Doc: docs/modules/bump.md
use semver::Version;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bump {
    Small,
    Patch,
    Minor,
    Major,
}

impl Bump {
    pub fn label(self) -> &'static str {
        match self {
            Bump::Small => "small",
            Bump::Patch => "patch",
            Bump::Minor => "minor",
            Bump::Major => "major",
        }
    }
}

pub fn apply(v: &Version, bump: Bump) -> Version {
    let mut next = match bump {
        Bump::Major => Version::new(v.major + 1, 0, 0),
        Bump::Minor => Version::new(v.major, v.minor + 1, 0),
        Bump::Patch | Bump::Small => Version::new(v.major, v.minor, v.patch + 1),
    };
    next.pre = semver::Prerelease::EMPTY;
    next.build = semver::BuildMetadata::EMPTY;
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn each_level_resets_the_lower_parts() {
        assert_eq!(apply(&v("1.2.3"), Bump::Major), v("2.0.0"));
        assert_eq!(apply(&v("1.2.3"), Bump::Minor), v("1.3.0"));
        assert_eq!(apply(&v("1.2.3"), Bump::Patch), v("1.2.4"));
    }

    #[test]
    fn small_is_a_patch_level_bump() {
        assert_eq!(apply(&v("0.1.0"), Bump::Small), v("0.1.1"));
    }

    #[test]
    fn prerelease_and_build_are_dropped() {
        assert_eq!(apply(&v("1.0.0-rc.1+abc"), Bump::Patch), v("1.0.1"));
    }
}
