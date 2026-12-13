//! Acceptance set of the comparator (03-curriculos-e-ats.md, "Cobertura mínima"):
//! 24 job/resume pairs, 12 in pt-BR and 12 in en-US, each with the expected
//! classification of every requirement.

use apply_nook_ats::{
    compare_at, comparable_language, detect_language, extract_requirements, merge_vocab, ActionCode, Classification,
    CompareInput, Lang, LangDetection, ReasonCode, ReqKind, SkillVocab,
};
use Classification::{Covered, Missing, NeedsReview, Partial};

/// Expected finding: a substring of the job excerpt (or `dep:<skill>` for a
/// suggested dependency), the kind, the classification and optionally the reason.
type Expect = (&'static str, ReqKind, Classification, Option<ReasonCode>);

struct Case {
    name: &'static str,
    lang: Lang,
    job: &'static str,
    resume: &'static str,
    lost: &'static [&'static str],
    profile: &'static [&'static str],
    expect: &'static [Expect],
    action: Option<(&'static str, ActionCode)>,
}

const R: ReqKind = ReqKind::Required;
const P: ReqKind = ReqKind::Preferred;
const D: ReqKind = ReqKind::SuggestedDependency;

const PT_HEAD: &str = "Ana Souza\nDesenvolvedora de software\nana@example.com · São Paulo, SP\n\nExperiência\n";
const EN_HEAD: &str = "John Carter\nSoftware engineer\njohn@example.com · Austin, TX\n\nExperience\n";

fn cases() -> Vec<Case> {
    vec![
        // ---------------------------------------------------------------- pt-BR
        Case {
            name: "pt explicit term and known alias",
            lang: Lang::PtBr,
            job: "Sobre a empresa\nSomos uma fintech com produtos para o varejo.\n\nRequisitos\n- Experiência com React\n- Conhecimento em PostgreSQL",
            resume: "Desenvolvedora · jan 2021 – atual\nVela Pagamentos\n• Desenvolvi as telas de pagamento com ReactJS e a camada de dados com Postgres.",
            lost: &[],
            profile: &[],
            expect: &[("React", R, Covered, None), ("PostgreSQL", R, Covered, None)],
            action: None,
        },
        Case {
            name: "pt required vs preferred",
            lang: Lang::PtBr,
            job: "Requisitos obrigatórios:\n- Experiência sólida com Java\n\nDiferenciais:\n- Docker, Kubernetes",
            resume: "Engenheira de software · mar 2019 – atual\nAtlas Logística\n• Mantive os serviços de rastreio em Java, com implantação em Docker.",
            lost: &[],
            profile: &["Kubernetes"],
            expect: &[("Java", R, Covered, None), ("Docker, Kubernetes", P, Partial, None)],
            action: Some(("Docker, Kubernetes", ActionCode::AddFromProfile)),
        },
        Case {
            name: "pt simple or",
            lang: Lang::PtBr,
            job: "O que buscamos\n- Experiência com Java ou Kotlin para o desenvolvimento de APIs",
            resume: "Desenvolvedora · 2020 – 2023\nMercado Norte\n• Criei APIs de catálogo em Kotlin com testes automatizados.",
            lost: &[],
            profile: &[],
            expect: &[("Java ou Kotlin", R, Covered, None)],
            action: None,
        },
        Case {
            name: "pt simple and",
            lang: Lang::PtBr,
            job: "Requisitos\n- Experiência com Java e SQL",
            resume: "Desenvolvedora · 2019 – 2022\nBanco Sul\n• Desenvolvi integrações em Java para a área de crédito.",
            lost: &[],
            profile: &["SQL"],
            expect: &[("Java e SQL", R, Partial, None)],
            action: Some(("Java e SQL", ActionCode::AddFromProfile)),
        },
        Case {
            name: "pt negation",
            lang: Lang::PtBr,
            job: "Requisitos\n- Experiência com AWS\n- Conhecimento em Azure",
            resume: "Desenvolvedora · 2021 – atual\nNuvem Clara\n• Sem experiência em AWS; atuei com Azure na migração dos sistemas internos.",
            lost: &[],
            profile: &[],
            expect: &[("AWS", R, Missing, Some(ReasonCode::Negated)), ("Azure", R, Covered, None)],
            action: Some(("AWS", ActionCode::None)),
        },
        Case {
            name: "pt minimum duration met",
            lang: Lang::PtBr,
            job: "Requisitos\n- Pelo menos três anos de experiência com Java",
            resume: "Desenvolvedora Java · jan 2020 – dez 2023\nBanco Sul\n• Mantive os sistemas de crédito e a integração com o legado.",
            lost: &[],
            profile: &[],
            expect: &[("três anos", R, Covered, None)],
            action: None,
        },
        Case {
            name: "pt minimum duration short",
            lang: Lang::PtBr,
            job: "Requisitos\n- Mínimo de 3 anos com Python",
            resume: "Analista de dados · jan 2023 – dez 2024\nVarejo Bom\n• Automatizei relatórios com Python e a equipe de vendas.",
            lost: &[],
            profile: &[],
            expect: &[("Python", R, Partial, Some(ReasonCode::InsufficientDuration))],
            action: None,
        },
        Case {
            name: "pt overlapping intervals",
            lang: Lang::PtBr,
            job: "Requisitos\n- 3+ anos de experiência com Java",
            resume: "Desenvolvedora · jan 2018 – dez 2019\nEmpresa Alfa\n• Desenvolvi os serviços de cobrança em Java.\nConsultora · jan 2019 – dez 2020\nEmpresa Beta\n• Apoiei a migração do sistema de estoque em Java para a nuvem.",
            lost: &[],
            profile: &[],
            expect: &[("3+ anos", R, Covered, None)],
            action: None,
        },
        Case {
            name: "pt technical terms with symbols",
            lang: Lang::PtBr,
            job: "Requisitos\n- Experiência com C++ e C#\n\nDesejável\n- Conhecimento de .NET",
            resume: "Desenvolvedora · 2018 – 2024\nIndústria Delta\n• Mantive o firmware em C e as ferramentas internas em C# com .NET para a linha de produção.",
            lost: &[],
            profile: &[],
            expect: &[("C++ e C#", R, Partial, None), (".NET", P, Covered, None)],
            action: None,
        },
        Case {
            name: "pt evidence affected by extraction",
            lang: Lang::PtBr,
            job: "Requisitos\n- Experiência com Java e SQL\n- Java ou Kotlin",
            resume: "Desenvolvedora · 2019 – 2023\nBanco Sul\n• Desenvolvi integrações em Java para a área de crédito.",
            lost: &["Consultas SQL otimizadas em Kotlin para o fechamento mensal"],
            profile: &[],
            expect: &[("Java e SQL", R, NeedsReview, Some(ReasonCode::ExtractionIncomplete)), ("Java ou Kotlin", R, Covered, None)],
            action: Some(("Java e SQL", ActionCode::FixExtraction)),
        },
        Case {
            name: "pt English stack terms and suggested dependency",
            lang: Lang::PtBr,
            job: "Buscamos uma pessoa para o time de pagamentos.\n\nRequisitos\n- Experiência com Spring Boot e PostgreSQL",
            resume: "Desenvolvedora · 2021 – atual\nVela Pagamentos\n• Construí os serviços de conciliação com Spring Boot e PostgreSQL.",
            lost: &[],
            profile: &[],
            expect: &[("Spring Boot", R, Covered, None), ("dep:Java", D, NeedsReview, None)],
            action: Some(("dep:Java", ActionCode::ConfirmDependency)),
        },
        Case {
            name: "pt undetermined duration and outside rules",
            lang: Lang::PtBr,
            job: "Requisitos\n- Pelo menos 2 anos de experiência com Docker\n- Experiência com produtos financeiros",
            resume: "Desenvolvedora · jan 2022 – atual\nVela Pagamentos\n• Melhorei a esteira de entrega da equipe.\n\nCompetências\nDocker · Git · SQL",
            lost: &[],
            profile: &[],
            expect: &[("Docker", R, NeedsReview, Some(ReasonCode::DurationUndetermined)), ("produtos financeiros", R, NeedsReview, Some(ReasonCode::OutsideRules))],
            action: Some(("produtos financeiros", ActionCode::ReviewManually)),
        },
        // ---------------------------------------------------------------- en-US
        Case {
            name: "en explicit term and known alias",
            lang: Lang::EnUs,
            job: "About us\nWe build tools for small shops.\n\nRequirements\n- Experience with Node.js and TypeScript",
            resume: "Backend engineer · Jan 2021 – Present\nShopline\n• Built the order service with NodeJS and TS for the checkout team.",
            lost: &[],
            profile: &[],
            expect: &[("Node.js and TypeScript", R, Covered, None)],
            action: None,
        },
        Case {
            name: "en required vs preferred",
            lang: Lang::EnUs,
            job: "What you need\n- Strong experience with Python\n\nNice to have\n- Kafka",
            resume: "Data engineer · 2019 – 2024\nRiver Analytics\n• Built the ingestion pipelines in Python for the analytics team.",
            lost: &[],
            profile: &[],
            expect: &[("Python", R, Covered, None), ("Kafka", P, Missing, None)],
            action: Some(("Kafka", ActionCode::ConfirmInProfile)),
        },
        Case {
            name: "en simple or with Go",
            lang: Lang::EnUs,
            job: "Requirements\n- Experience with Go or Rust\n- You go the extra mile for the team",
            resume: "Platform engineer · 2020 – 2024\nCloudy\n• Wrote the scheduler in Golang and the CLI that the teams use every day.",
            lost: &[],
            profile: &[],
            expect: &[("Go or Rust", R, Covered, None), ("extra mile", R, NeedsReview, Some(ReasonCode::OutsideRules))],
            action: None,
        },
        Case {
            name: "en simple and",
            lang: Lang::EnUs,
            job: "Requirements\n- Hands-on experience with AWS and Terraform",
            resume: "DevOps engineer · 2021 – 2024\nCloudy\n• Managed the AWS accounts and the deployment pipelines of the company.",
            lost: &[],
            profile: &[],
            expect: &[("AWS and Terraform", R, Partial, None)],
            action: Some(("AWS and Terraform", ActionCode::ConfirmInProfile)),
        },
        Case {
            name: "en negation",
            lang: Lang::EnUs,
            job: "Requirements\n- Kubernetes experience is required\n- Docker",
            resume: "Developer · 2022 – 2024\nShopline\n• Packaged the services with Docker for the QA team. No Kubernetes experience.",
            lost: &[],
            profile: &[],
            expect: &[("Kubernetes", R, Missing, Some(ReasonCode::Negated)), ("Docker", R, Covered, None)],
            action: None,
        },
        Case {
            name: "en minimum duration by declaration",
            lang: Lang::EnUs,
            job: "Requirements\n- At least three years of Java experience",
            resume: "Senior developer · Mar 2024 – Present\nAcme Bank\n• I have 5 years of Java in payment systems for the retail bank.",
            lost: &[],
            profile: &[],
            expect: &[("three years", R, Covered, None)],
            action: None,
        },
        Case {
            name: "en minimum duration short",
            lang: Lang::EnUs,
            job: "Requirements\n- 5+ years of experience with React",
            resume: "Frontend engineer · Jan 2023 – Present\nShopline\n• Built the storefront in React with the design team.",
            lost: &[],
            profile: &[],
            expect: &[("React", R, Partial, Some(ReasonCode::InsufficientDuration))],
            action: None,
        },
        Case {
            name: "en overlapping intervals",
            lang: Lang::EnUs,
            job: "Requirements\n- At least 3 years with Kotlin",
            resume: "Android developer · Jan 2019 – Dec 2020\nAppCo\n• Built the main app in Kotlin.\nContractor · Jan 2020 – Dec 2021\nMobile Labs\n• Maintained the Kotlin SDK for the partners.",
            lost: &[],
            profile: &[],
            expect: &[("Kotlin", R, Covered, None)],
            action: None,
        },
        Case {
            name: "en technical terms with symbols",
            lang: Lang::EnUs,
            job: "Requirements\n- C++ is required\n- C#/.NET is a plus",
            resume: "Developer · 2018 – 2024\nFactory Systems\n• Wrote drivers in C and the desktop tools in .NET for the plant.",
            lost: &[],
            profile: &[],
            expect: &[("C++", R, Missing, None), ("C#/.NET", P, Covered, None)],
            action: None,
        },
        Case {
            name: "en evidence affected by extraction",
            lang: Lang::EnUs,
            job: "Requirements\n- Experience with React and GraphQL\n- TypeScript or JavaScript",
            resume: "Frontend engineer · 2020 – 2024\nShopline\n• Built the storefront in React and TypeScript with the design team.",
            lost: &["Designed the GraphQL gateway in JavaScript"],
            profile: &[],
            expect: &[("React and GraphQL", R, NeedsReview, Some(ReasonCode::ExtractionIncomplete)), ("TypeScript or JavaScript", R, Covered, None)],
            action: None,
        },
        Case {
            name: "en lost period makes duration need review",
            lang: Lang::EnUs,
            job: "We are hiring a data engineer for the analytics team.\n\nRequirements\n- 3+ years of Python",
            resume: "River Analytics\n• Built the ingestion pipelines in Python for the analytics team.",
            lost: &["Data engineer · Jan 2018 – Dec 2021"],
            profile: &[],
            expect: &[("Python", R, NeedsReview, Some(ReasonCode::ExtractionIncomplete))],
            action: None,
        },
        Case {
            name: "en dependency confirmed in profile",
            lang: Lang::EnUs,
            job: "Requirements\n- Experience with Django and REST APIs",
            resume: "Backend developer · 2021 – 2024\nShopline\n• Built the REST APIs of the catalog with Django for the mobile team.",
            lost: &[],
            profile: &["Python"],
            expect: &[("Django", R, Covered, None), ("dep:Python", D, Missing, None)],
            action: Some(("dep:Python", ActionCode::AddFromProfile)),
        },
    ]
}

fn run(case: &Case) {
    let head = if case.lang == Lang::PtBr { PT_HEAD } else { EN_HEAD };
    let resume = format!("{head}{}\n", case.resume);
    assert_eq!(detect_language(case.job), LangDetection::Detected(case.lang), "{}: job language", case.name);
    assert_eq!(detect_language(&resume), LangDetection::Detected(case.lang), "{}: resume language", case.name);

    let vocab: Vec<SkillVocab> = merge_vocab(&[]);
    let reqs = extract_requirements(case.job, case.lang, &vocab);
    let lost: Vec<String> = case.lost.iter().map(|s| s.to_string()).collect();
    let profile: Vec<String> = case.profile.iter().map(|s| s.to_string()).collect();
    let input = CompareInput { requirements: &reqs, pdf_text: &resume, lang: case.lang, vocab: &vocab, lost_fragments: &lost, profile_skills: &profile, described_skills: None };
    let findings = compare_at(&input, 2026, 12);

    let summary: Vec<String> = findings
        .iter()
        .map(|f| format!("{:?} {:?} {:?} {:?} [{}] {:?}", f.requirement.kind, f.classification, f.reason, f.action, f.requirement.excerpt, f.requirement.condition))
        .collect();
    assert_eq!(findings.len(), case.expect.len(), "{}: findings\n{}", case.name, summary.join("\n"));

    let find = |key: &str| {
        findings
            .iter()
            .find(|f| match key.strip_prefix("dep:") {
                Some(skill) => f.requirement.kind == ReqKind::SuggestedDependency && apply_nook_ats::condition_skills(&f.requirement.condition) == vec![skill.to_string()],
                None => f.requirement.kind != ReqKind::SuggestedDependency && f.requirement.excerpt.contains(key),
            })
            .unwrap_or_else(|| panic!("{}: no finding for {key}\n{}", case.name, summary.join("\n")))
    };
    for (key, kind, class, reason) in case.expect {
        let f = find(key);
        assert_eq!((f.requirement.kind, f.classification), (*kind, *class), "{}: {key}\n{}", case.name, summary.join("\n"));
        if reason.is_some() {
            assert_eq!(f.reason, *reason, "{}: reason of {key}", case.name);
        }
        if *class == Covered {
            assert!(!f.evidence.is_empty(), "{}: evidence of {key}", case.name);
        }
    }
    if let Some((key, action)) = case.action {
        assert_eq!(find(key).action, action, "{}: action of {key}", case.name);
    }
}

#[test]
fn acceptance_set_has_twelve_pairs_per_language() {
    let all = cases();
    assert_eq!(all.iter().filter(|c| c.lang == Lang::PtBr).count(), 12);
    assert_eq!(all.iter().filter(|c| c.lang == Lang::EnUs).count(), 12);
}

#[test]
fn acceptance_set_classifications() {
    for case in cases() {
        run(&case);
    }
}

#[test]
fn comparison_unavailable_when_languages_differ_or_are_undetermined() {
    let pt_job = detect_language("Requisitos\n- Experiência com Java e SQL para atuar no time de dados da empresa");
    let en_resume = detect_language("Built the ingestion pipelines in Python for the analytics team and the data platform.");
    assert_eq!(pt_job, LangDetection::Detected(Lang::PtBr));
    assert_eq!(en_resume, LangDetection::Detected(Lang::EnUs));
    assert_eq!(comparable_language(pt_job, en_resume), None);
    assert_eq!(comparable_language(pt_job, LangDetection::Detected(Lang::PtBr)), Some(Lang::PtBr));

    let short = detect_language("Java Developer – Remote");
    assert_eq!(short, LangDetection::Undetermined);
    assert_eq!(comparable_language(short, en_resume), None);
}

#[test]
fn profile_vocabulary_extends_matching() {
    let vocab = merge_vocab(&[SkillVocab { name: "Camunda".into(), aliases: vec!["Camunda BPM".into()] }]);
    let reqs = extract_requirements("Requisitos\n- Experiência com Camunda", Lang::PtBr, &vocab);
    let text = "Desenvolvedora · 2020 – 2022\n• Orquestrei processos com Camunda BPM.";
    let input = CompareInput { requirements: &reqs, pdf_text: text, lang: Lang::PtBr, vocab: &vocab, lost_fragments: &[], profile_skills: &[], described_skills: None };
    assert_eq!(compare_at(&input, 2026, 12)[0].classification, Covered);
}
