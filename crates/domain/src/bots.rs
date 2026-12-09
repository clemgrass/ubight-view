//! La regla de bots (requisitos, "Bots"). Pura, sin IO.

use crate::pull_request::Author;

/// Los logins que cuentan como bot aunque el servicio diga que son personas.
///
/// Hace falta porque un Renovate con PAT aparece como `User`. La lista viene
/// de la config (#32); aquí solo se aplica.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bots {
    logins: Vec<String>,
}

impl Bots {
    pub fn new<S: Into<String>>(logins: impl IntoIterator<Item = S>) -> Self {
        Self {
            logins: logins.into_iter().map(Into::into).collect(),
        }
    }

    /// Si `author` es un bot: el servicio lo marca como tal o su login está
    /// en la lista. El login se compara sin distinguir mayúsculas, como hace
    /// GitHub.
    pub fn is_bot(&self, author: &Author) -> bool {
        author.is_bot
            || self
                .logins
                .iter()
                .any(|login| login.eq_ignore_ascii_case(&author.person.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::Person;

    fn author(login: &str, is_bot: bool) -> Author {
        Author {
            person: Person {
                id: login.to_owned(),
                name: login.to_owned(),
            },
            is_bot,
        }
    }

    #[test]
    fn bot_type_is_a_bot_without_a_list() {
        assert!(Bots::default().is_bot(&author("renovate-demo[bot]", true)));
    }

    #[test]
    fn login_in_the_list_is_a_bot() {
        let bots = Bots::new(["deps-demo"]);

        assert!(bots.is_bot(&author("deps-demo", false)));
    }

    #[test]
    fn login_in_the_list_with_other_case_is_a_bot() {
        let bots = Bots::new(["Deps-Demo"]);

        assert!(bots.is_bot(&author("deps-demo", false)));
    }

    #[test]
    fn person_outside_the_list_is_not_a_bot() {
        let bots = Bots::new(["deps-demo"]);

        assert!(!bots.is_bot(&author("ana-demo", false)));
        // Un login que solo contiene al de la lista tampoco.
        assert!(!bots.is_bot(&author("deps-demo-2", false)));
        assert!(!Bots::default().is_bot(&author("deps-demo", false)));
    }
}
