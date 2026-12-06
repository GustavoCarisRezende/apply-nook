//! Built-in skill vocabulary, aliases and dependencies between skills.

use crate::text::fold;
use crate::SkillVocab;

/// (canonical name, aliases) of the built-in vocabulary.
const BUILTIN: &[(&str, &[&str])] = &[
    ("JavaScript", &["JS", "ECMAScript", "ES6"]),
    ("TypeScript", &["TS"]),
    ("React", &["React.js", "ReactJS", "React JS"]),
    ("React Native", &[]),
    ("Next.js", &["NextJS", "Next JS"]),
    ("Angular", &["AngularJS", "Angular.js"]),
    ("Vue.js", &["Vue", "VueJS", "Vue JS"]),
    ("Node.js", &["Node", "NodeJS", "Node JS"]),
    ("Express", &["Express.js", "ExpressJS"]),
    ("NestJS", &["Nest.js"]),
    ("HTML", &["HTML5"]),
    ("CSS", &["CSS3"]),
    ("Sass", &["SCSS"]),
    ("Tailwind CSS", &["Tailwind", "TailwindCSS"]),
    ("Java", &[]),
    ("Spring Boot", &["SpringBoot"]),
    ("Spring Framework", &["Spring MVC"]),
    ("Hibernate", &["JPA"]),
    ("Quarkus", &[]),
    ("Kotlin", &[]),
    ("Scala", &[]),
    ("C", &[]),
    ("C++", &["CPP"]),
    ("C#", &["CSharp", "C Sharp"]),
    (".NET", &["dotnet", ".NET Core", ".NET Framework"]),
    ("ASP.NET", &["ASP.NET Core"]),
    ("Go", &["Golang"]),
    ("Rust", &[]),
    ("Python", &[]),
    ("Django", &[]),
    ("Flask", &[]),
    ("FastAPI", &[]),
    ("Pandas", &[]),
    ("Ruby", &[]),
    ("Ruby on Rails", &["Rails", "RoR"]),
    ("PHP", &[]),
    ("Laravel", &[]),
    ("Swift", &[]),
    ("Objective-C", &[]),
    ("Flutter", &[]),
    ("Dart", &[]),
    ("Elixir", &[]),
    ("SQL", &[]),
    ("PostgreSQL", &["Postgres", "Postgre"]),
    ("MySQL", &[]),
    ("SQL Server", &["MSSQL"]),
    ("Oracle Database", &["Oracle DB", "PL/SQL"]),
    ("SQLite", &[]),
    ("MongoDB", &["Mongo"]),
    ("Redis", &[]),
    ("Elasticsearch", &["Elastic Search", "OpenSearch"]),
    ("Kafka", &["Apache Kafka"]),
    ("RabbitMQ", &[]),
    ("AWS", &["Amazon Web Services"]),
    ("Azure", &["Microsoft Azure"]),
    ("Google Cloud", &["GCP", "Google Cloud Platform"]),
    ("Docker", &[]),
    ("Kubernetes", &["K8s"]),
    ("Terraform", &[]),
    ("Linux", &[]),
    ("Git", &["GitHub", "GitLab"]),
    ("CI/CD", &["CI / CD", "integração contínua", "continuous integration", "GitHub Actions", "Jenkins"]),
    ("REST", &["RESTful", "REST API", "REST APIs", "API REST", "APIs REST"]),
    ("GraphQL", &[]),
    ("gRPC", &[]),
    ("Microservices", &["microsserviços", "microserviços", "microservice", "micro-services"]),
    ("Accessibility", &["Acessibilidade", "a11y", "WCAG"]),
    ("Automated testing", &["Testes automatizados", "testes automatizados", "automated tests", "test automation", "testes unitários", "unit testing", "unit tests"]),
    ("Jest", &[]),
    ("Cypress", &[]),
    ("Playwright", &[]),
    ("JUnit", &[]),
    ("TDD", &["Test-Driven Development", "desenvolvimento orientado a testes"]),
    ("Design systems", &["Design system", "sistema de design", "sistemas de design"]),
    ("Figma", &[]),
    ("Agile", &["metodologias ágeis", "métodos ágeis", "Scrum", "Kanban"]),
    ("Machine learning", &["aprendizado de máquina", "ML"]),
    ("Data engineering", &["engenharia de dados"]),
    ("Spark", &["Apache Spark", "PySpark"]),
    ("Airflow", &["Apache Airflow"]),
    ("Power BI", &["PowerBI"]),
    ("Android", &[]),
    ("iOS", &[]),
    ("Observability", &["observabilidade", "Prometheus", "Grafana"]),
];

/// (skill, implied skill) relations between distinct skills.
const DEPENDENCIES: &[(&str, &str)] = &[
    ("Spring Boot", "Java"),
    ("Spring Framework", "Java"),
    ("Hibernate", "Java"),
    ("Quarkus", "Java"),
    ("JUnit", "Java"),
    ("Django", "Python"),
    ("Flask", "Python"),
    ("FastAPI", "Python"),
    ("Pandas", "Python"),
    ("Ruby on Rails", "Ruby"),
    ("Laravel", "PHP"),
    ("Next.js", "React"),
    ("React Native", "React"),
    ("Angular", "TypeScript"),
    ("NestJS", "Node.js"),
    ("Express", "Node.js"),
    ("ASP.NET", ".NET"),
    (".NET", "C#"),
    ("Flutter", "Dart"),
];

/// Built-in vocabulary of common technical skills with their aliases.
pub fn builtin_vocab() -> Vec<SkillVocab> {
    BUILTIN
        .iter()
        .map(|(name, aliases)| SkillVocab {
            name: (*name).to_string(),
            aliases: aliases.iter().map(|a| (*a).to_string()).collect(),
        })
        .collect()
}

/// Built-in `(skill, implied skill)` pairs, e.g. `("Spring Boot", "Java")`.
pub fn builtin_dependencies() -> Vec<(&'static str, &'static str)> {
    DEPENDENCIES.to_vec()
}

/// Merges the profile vocabulary with the built-in one.
///
/// Profile entries come first and keep their names. A built-in entry that
/// shares a name or alias with a profile entry contributes its aliases to it
/// instead of appearing twice.
pub fn merge_vocab(profile: &[SkillVocab]) -> Vec<SkillVocab> {
    let mut merged: Vec<SkillVocab> = Vec::new();
    for entry in profile {
        match merged.iter_mut().find(|m| shares_term(m, entry)) {
            Some(existing) => add_aliases(existing, entry),
            None => merged.push(entry.clone()),
        }
    }
    let profile_len = merged.len();
    for entry in builtin_vocab() {
        match merged[..profile_len].iter_mut().find(|m| shares_term(m, &entry)) {
            Some(existing) => add_aliases(existing, &entry),
            None => merged.push(entry),
        }
    }
    merged
}

fn terms(v: &SkillVocab) -> impl Iterator<Item = String> + '_ {
    std::iter::once(&v.name).chain(v.aliases.iter()).map(|t| fold(t.trim()))
}

fn shares_term(a: &SkillVocab, b: &SkillVocab) -> bool {
    let bt: Vec<String> = terms(b).collect();
    terms(a).any(|t| bt.contains(&t))
}

fn add_aliases(target: &mut SkillVocab, from: &SkillVocab) {
    for term in std::iter::once(&from.name).chain(from.aliases.iter()) {
        let f = fold(term);
        if !terms(target).any(|t| t == f) {
            target.aliases.push(term.clone());
        }
    }
}

/// Canonical comparison key of a skill name: the folded built-in name when the
/// term is a known name or alias, otherwise the folded term itself.
pub(crate) fn canonical_key(name: &str, vocab: &[SkillVocab]) -> String {
    let f = fold(name.trim());
    vocab
        .iter()
        .find(|v| terms(v).any(|t| t == f))
        .map(|v| fold(&v.name))
        .unwrap_or(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_takes_priority_and_absorbs_builtin_aliases() {
        let profile = vec![SkillVocab { name: "ReactJS".into(), aliases: vec![] }];
        let merged = merge_vocab(&profile);
        assert_eq!(merged[0].name, "ReactJS");
        assert!(merged[0].aliases.iter().any(|a| a == "React"));
        assert!(!merged.iter().skip(1).any(|v| v.name == "React"));
    }

    #[test]
    fn canonical_key_resolves_aliases() {
        let v = builtin_vocab();
        assert_eq!(canonical_key("Postgres", &v), "postgresql");
        assert_eq!(canonical_key("Inglês", &v), "ingles");
    }

    #[test]
    fn dependencies_reference_known_skills() {
        let v = builtin_vocab();
        for (a, b) in builtin_dependencies() {
            assert!(v.iter().any(|s| s.name == a) && v.iter().any(|s| s.name == b), "{a} -> {b}");
        }
    }
}
