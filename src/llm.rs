//! Le seul LLM d'EDIVID : il monte, se relit, et répond dans la conversation par des actions.
//! Réflexion décidée ici, pas par l'utilisateur : montage et critique avec, conversation sans.

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use serde_json::{json, Value};

use crate::decoupe::court;
use crate::etat::EtatPartage;
use crate::modele::{maintenant, Chapitre, Decision, Montage, Phrase, Projet};
use crate::reglages::{self, texte, vrai};

const REGIMES: &[&str] = &["respiration", "rafale", "impact"];
const CADRES: &[&str] = &["large", "moyen", "visage", "yeux"];
const TRANSITIONS: &[&str] = &["flash", "fondu", "zoom", "glisse", "glitch"];
const POSITIONS: &[&str] = &["plein", "centre", "haut", "bas", "haut_gauche", "haut_droite", "bas_gauche", "bas_droite"];

pub async fn appeler(etat: &EtatPartage, projet: &str, systeme: &str, contenu: &str, schema: &Value,
                     reflexion: bool) -> Result<Value> {
    etat.carte.llm_debut(etat, projet).await?;
    let num_ctx = fenetre(systeme, contenu);
    let reponse = etat
        .http
        .post(format!("{}/api/chat", etat.cfg.ollama))
        .json(&json!({
            "model": etat.cfg.modele_llm, "stream": false, "think": reflexion, "format": schema,
            "keep_alive": "10m",
            "options": {"num_ctx": num_ctx, "temperature": 0.4},
            "messages": [{"role": "system", "content": systeme}, {"role": "user", "content": contenu}]
        }))
        .timeout(Duration::from_secs(3600))
        .send()
        .await;
    etat.carte.llm_fin().await;
    let corps: Value = reponse.context("Ollama injoignable")?.json().await?;
    if let Some(e) = corps.get("error") {
        return Err(anyhow!("Ollama : {e}"));
    }
    let message = corps["message"]["content"].as_str().unwrap_or_default();
    if corps["done_reason"].as_str() == Some("length") {
        return Err(anyhow!("réponse du LLM coupée : fenêtre de {num_ctx} jetons pleine (entrée trop longue)"));
    }
    serde_json::from_str(message).with_context(|| format!("réponse du LLM illisible : {}", court(message)))
}

/// Fenêtre de contexte taillée sur l'entrée : la réponse d'un montage (une entrée par phrase) et la
/// réflexion croissent avec la transcription. 32 768 fixes coupaient un projet de 22 min (2026-11-11 :
/// ~12 000 jetons d'entrée, réponse tronquée). Estimation prudente : 3 caractères par jeton, entrée ×3
/// (entrée + réponse + réflexion) + 16 384 de marge, arrondi à 8 192, entre 32 768 et 131 072.
fn fenetre(systeme: &str, contenu: &str) -> usize {
    let entree = (systeme.chars().count() + contenu.chars().count()) / 3;
    let voulu = entree * 3 + 16_384;
    (voulu.div_ceil(8_192) * 8_192).clamp(32_768, 131_072)
}

fn schema_montage() -> Value {
    json!({
        "type": "object",
        "properties": {
            "accroche": {"type": "array", "items": {"type": "integer"}},
            "chapitres": {"type": "array", "items": {"type": "object", "properties": {
                "phrase": {"type": "integer"}, "titre": {"type": "string"}}, "required": ["phrase", "titre"]}},
            "phrases": {"type": "array", "items": {"type": "object", "properties": {
                "id": {"type": "integer"},
                "garder": {"type": "boolean"},
                "regime": {"type": "string", "enum": REGIMES},
                "cadre": {"type": "string", "enum": CADRES},
                "transition": {"anyOf": [{"type": "string", "enum": TRANSITIONS}, {"type": "null"}]},
                "mots_forts": {"type": "array", "items": {"type": "string"}}},
                "required": ["id", "garder", "regime", "cadre", "transition", "mots_forts"]}},
            "notes": {"type": "array", "items": {"type": "string"}}
        },
        "required": ["accroche", "chapitres", "phrases", "notes"]
    })
}

pub fn consigne_monteur(p: &Projet, plusieurs_rushs: bool) -> String {
    let r = &p.reglages;
    let redites = match texte(r, "coupe_redites").as_str() {
        "aucune" => "Ne coupe presque rien : seulement les phrases ratées, inaudibles ou reprises aussitôt.",
        "legere" => "Coupe peu : vise à retirer environ 10 à 15 % de la durée parlée.",
        "forte" => "Coupe franchement : vise à retirer environ 35 à 45 % de la durée parlée, sans perdre une idée essentielle.",
        _ => "Vise à retirer environ 20 à 30 % de la durée parlée, jamais une idée essentielle.",
    };
    let cadres = if texte(r, "zooms") == "aucun" {
        "cadre : toujours \"large\" (les zooms sont désactivés).".to_string()
    } else {
        let yeux = if vrai(r, "yeux") {
            "\"yeux\" (très gros plan sur le regard — rare, réservé aux deux ou trois phrases les plus intenses de toute la vidéo)"
        } else {
            "jamais \"yeux\" (désactivé)"
        };
        format!("cadre : \"large\" (image entière), \"moyen\", \"visage\" (gros plan), {yeux}. \
                 Un cadre se tient : garde le même sur les phrases d'une même idée (souvent deux à cinq de suite), et \
                 change-le pour marquer une idée nouvelle, le début d'une énumération ou une phrase forte. Un changement de \
                 cadre sans raison se voit comme un sursaut de caméra. \"impact\" prend \"visage\" ou \"yeux\". \
                 \"respiration\" prend \"large\" ou \"moyen\".")
    };
    let transitions = match texte(r, "transition").as_str() {
        "coupe" => "transition : toujours null (coupes franches).".to_string(),
        "auto" => "transition : au début d'une nouvelle partie seulement (changement de sujet net), sinon null ; trois à six au total. \
                   Choisis le style selon l'ambiance : \"flash\" (énergique), \"fondu\" (émotion, gravité), \"zoom\" (révélation), \
                   \"glisse\" (enchaînement), \"glitch\" (humour, décalage)."
            .to_string(),
        s => format!("transition : \"{s}\" au début d'une nouvelle partie seulement (changement de sujet net), sinon null ; trois à six au total."),
    };
    let accroche = if vrai(r, "accroche") {
        "accroche : une à trois phrases (numéros) parmi les plus fortes de la vidéo, montées en ouverture pour accrocher dans les \
         cinq premières secondes ; durée totale sous 8 secondes. Choisis-les APRÈS la première minute : l'accroche ne doit jamais \
         redire l'introduction, qui suit immédiatement."
    } else {
        "accroche : liste vide (désactivée)."
    };
    // La répartition des styles de coupe suit les réglages Autocut : on ne monte pas en rafales une vidéo où la personne a
    // choisi de garder les silences ou un rythme ample.
    let regimes = if crate::reglages::regime_par_defaut(r) == "respiration" {
        "Les réglages demandent un montage posé (silences gardés ou rythme ample) : \"respiration\" par défaut, pour la grande \
         majorité des phrases. \"rafale\" seulement pour une vraie énumération dite d'un trait (moins de 10 % des phrases), \
         \"impact\" rare (une phrase choc de temps en temps, moins de 10 %)."
    } else if texte(r, "rythme") == "nerveux" {
        "La majorité en \"rafale\" ; \"respiration\" et \"impact\" sont des événements (chacun environ 10 à 20 % des phrases)."
    } else {
        "Répartis selon le contenu : \"respiration\" pour le récit et les explications posées, \"rafale\" pour les passages \
         informatifs serrés, à parts proches ; \"impact\" environ 10 % des phrases."
    };
    let maison = consignes_maison(p);
    let rushs = if plusieurs_rushs {
        "\nLes phrases viennent de plusieurs rushs (numéro indiqué). Une même idée dite dans plusieurs prises : garde la meilleure, coupe les autres."
    } else {
        ""
    };
    let seances = if p.rushs.iter().any(|r| r.fiche.seance) {
        "\nLes phrases marquées « séance » appartiennent à une séance de sport filmée en plan fixe : elles sont toutes gardées, \
         en continu, silences compris, et le logiciel les monte lui-même. Pour elles : garder true, regime \"respiration\", cadre \
         \"large\", transition null, mots_forts au choix ; ne les prends jamais pour l'accroche. Tu peux y placer des chapitres \
         (un par exercice, par exemple). Tes choix portent sur les autres phrases."
    } else {
        ""
    };
    format!(
        "Tu es monteur vidéo pour YouTube. Tu montes une vidéo face caméra (une personne qui parle) pour la rendre rythmée et \
captivante, comme les meilleurs créateurs : coupes sèches, zooms, variations de rythme.

Tu reçois la transcription en phrases numérotées : début et fin en secondes, silence qui précède, énergie de la voix (dB par \
rapport à la moyenne ; positif = voix plus engagée).{rushs}{seances}

Phrase par phrase, tu décides :
- garder : true ou false. Coupe les répétitions, faux départs, phrases ratées ou reprises, digressions sans valeur, formules \
creuses. Si la même idée est dite deux fois de suite, garde la meilleure prise (souvent la seconde). Garde ce qui porte le sens, \
l'émotion, la personnalité. {redites}
- regime : \"respiration\" (récit, émotion, confidence, idée centrale : plan plus large, on laisse vivre les silences), \
\"rafale\" (informatif, énumérations, listes : coupes serrées, rythme soutenu), \"impact\" (phrase choc, formule qui \
résume, chute, chiffre marquant : zoom serré, coupe sèche). {regimes}
- {cadres}
- {transitions}
- mots_forts : un à trois mots de la phrase à mettre en couleur dans les sous-titres (mots porteurs de sens), ou liste vide.

Tu choisis aussi :
- {accroche}
- chapitres : les grandes parties, avec le numéro de la phrase où chacune commence et un titre court (2 à 5 mots).
- notes : deux à quatre phrases courtes qui expliquent tes choix principaux, pour la personne qui monte.

Réponds uniquement en JSON.{maison}"
    )
}

/// Consignes de la personne, ajoutées à celles du LLM.
fn consignes_maison(p: &Projet) -> String {
    let c = p.consignes.trim();
    if c.is_empty() {
        String::new()
    } else {
        format!("\n\nCONSIGNES DE LA PERSONNE QUI MONTE (à suivre en priorité, dans le respect des valeurs permises) :\n{c}")
    }
}

pub const CONSIGNE_CRITIQUE: &str = "Tu es chef monteur. Un monteur a proposé le montage ci-dessous pour une vidéo YouTube face \
caméra. Relis-le comme un spectateur exigeant qui décroche à la moindre monotonie, puis rends la version corrigée complète.

Vérifie :
- l'accroche est-elle la plus forte possible, compréhensible sans contexte, et ne redit-elle pas l'introduction ?
- y a-t-il des tunnels : plus de 4 phrases de suite au même régime, ou plus de 25 secondes sans changement de cadre ?
- y a-t-il de l'agitation : un cadre qui change presque à chaque phrase, sans idée nouvelle pour le justifier ?
- les \"impact\" sont-ils de vraies formules choc ? Les \"yeux\" sont-ils rares (trois au plus) et mérités ?
- les \"respiration\" tombent-elles sur les vrais moments d'émotion ou de récit ? (Si les réglages demandent un montage posé, \"respiration\" est la norme : ne la remplace pas par \"rafale\".)
- a-t-on coupé une idée essentielle, un souvenir personnel, une phrase forte ? A-t-on gardé des répétitions ou faux départs ?
- les chapitres découpent-ils bien la vidéo ?
Respecte les mêmes règles que le monteur (valeurs permises, réglages, phrases de séance). Si les réglages se terminent \
par des CONSIGNES DE LA PERSONNE QUI MONTE, elles priment sur cette liste de vérifications : ne défais jamais ce qu'elles \
demandent.

Rends le montage corrigé complet, au même format JSON. Dans \"notes\", trois à cinq phrases courtes : ce que tu as changé et pourquoi.";

fn transcription(ps: &[Phrase], rangs: &HashMap<String, usize>, seances: &std::collections::HashSet<String>) -> String {
    ps.iter()
        .enumerate()
        .map(|(i, p)| {
            let rush = if rangs.len() > 1 { format!(" | rush {}", rangs[&p.rush] + 1) } else { String::new() };
            let seance = if seances.contains(&p.rush) { " | séance" } else { "" };
            format!("[{i}] {:.1}–{:.1}s | silence {:.1}s | {:+.0} dB{rush}{seance} | {}", p.t0, p.t1, p.silence_avant, p.db, p.texte)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn vers_montage(v: &Value, ps: &[Phrase], regime_defaut: &str) -> Montage {
    let cle = |i: &Value| i.as_u64().and_then(|i| ps.get(i as usize)).map(|p| p.cle.clone());
    let mut decisions: HashMap<String, Decision> = HashMap::new();
    for d in v["phrases"].as_array().into_iter().flatten() {
        let Some(c) = cle(&d["id"]) else { continue };
        let choisir = |champ: &str, permis: &[&str], defaut: &str| {
            d[champ].as_str().filter(|s| permis.contains(s)).unwrap_or(defaut).to_string()
        };
        decisions.insert(c.clone(), Decision {
            cle: c,
            garder: d["garder"].as_bool().unwrap_or(true),
            regime: choisir("regime", REGIMES, regime_defaut),
            cadre: choisir("cadre", CADRES, "moyen"),
            transition: d["transition"].as_str().filter(|s| TRANSITIONS.contains(s)).map(String::from),
            mots_forts: d["mots_forts"].as_array().into_iter().flatten().filter_map(|m| m.as_str().map(String::from)).collect(),
            transition_choisie: None,
            mouvement: None, masques: vec![], emphase: None, forces: vec![],
        });
    }
    // Une phrase oubliée par le LLM est gardée plutôt que perdue.
    let phrases = ps
        .iter()
        .map(|p| decisions.remove(&p.cle).unwrap_or(Decision {
            cle: p.cle.clone(),
            garder: true,
            regime: regime_defaut.into(),
            cadre: "moyen".into(),
            transition: None,
            mots_forts: vec![],
            transition_choisie: None,
            mouvement: None, masques: vec![], emphase: None, forces: vec![],
        }))
        .collect();
    Montage {
        cree: maintenant(),
        phrases,
        accroche: v["accroche"].as_array().into_iter().flatten().filter_map(cle).collect(),
        accroche_choisie: false,
        chapitres: v["chapitres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| Some(Chapitre { cle: cle(&c["phrase"])?, titre: c["titre"].as_str()?.to_string() }))
            .collect(),
        notes: v["notes"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(String::from)).collect(),
    }
}

fn vers_json(m: &Montage, ps: &[Phrase]) -> Value {
    let rang: HashMap<&str, usize> = ps.iter().enumerate().map(|(i, p)| (p.cle.as_str(), i)).collect();
    json!({
        "accroche": m.accroche.iter().filter_map(|c| rang.get(c.as_str())).collect::<Vec<_>>(),
        "chapitres": m.chapitres.iter().filter_map(|c| Some(json!({"phrase": rang.get(c.cle.as_str())?, "titre": c.titre}))).collect::<Vec<_>>(),
        "phrases": m.phrases.iter().filter_map(|d| Some(json!({"id": rang.get(d.cle.as_str())?, "garder": d.garder,
            "regime": d.regime, "cadre": d.cadre, "transition": d.transition, "mots_forts": d.mots_forts}))).collect::<Vec<_>>(),
        "notes": m.notes,
    })
}

/// Montage complet : proposition puis relecture critique.
pub async fn monter(etat: &EtatPartage, p: &Projet, ps: &[Phrase]) -> Result<Montage> {
    let rangs: HashMap<String, usize> = p.rushs.iter().enumerate().map(|(i, r)| (r.id.clone(), i)).collect();
    let seances = p.rushs.iter().filter(|r| r.fiche.seance).map(|r| r.id.clone()).collect();
    let texte_ps = transcription(ps, &rangs, &seances);
    let consigne = consigne_monteur(p, rangs.len() > 1);
    let schema = schema_montage();
    etat.signaler(&p.id, "Le LLM monte la vidéo", 10.0);
    let premier = vers_montage(&appeler(etat, &p.id, &consigne, &texte_ps, &schema, true).await?, ps, crate::reglages::regime_par_defaut(&p.reglages));
    etat.signaler(&p.id, "Le LLM relit son montage", 55.0);
    let contenu = format!("RÉGLAGES ET RÈGLES DU MONTEUR :\n{consigne}\n\nTRANSCRIPTION :\n{texte_ps}\n\nMONTAGE PROPOSÉ :\n{}",
                          vers_json(&premier, ps));
    match appeler(etat, &p.id, CONSIGNE_CRITIQUE, &contenu, &schema, true).await {
        Ok(v) => Ok(vers_montage(&v, ps, crate::reglages::regime_par_defaut(&p.reglages))),
        Err(e) => {
            tracing::warn!("critique en échec, montage d'origine gardé : {e}");
            Ok(premier)
        }
    }
}

// ---------------------------------------------------------------- conversation

fn schema_incrustations() -> Value {
    json!({"type": "array", "items": {"type": "object", "properties": {
        "media": {"type": "string"},
        "effet": {"type": "string", "enum": ["", "secousse", "noir_blanc"]},
        "texte": {"type": "string"},
        "phrase": {"type": "integer"},
        "decalage": {"type": "number"},
        "duree": {"type": "number"},
        "position": {"type": "string", "enum": POSITIONS},
        "taille": {"type": "number"},
        "entree": {"type": "string", "enum": ENTREES},
        "couleur": {"type": "string", "enum": ["blanc", "jaune", "noir"]},
        "fond": {"type": "string", "enum": ["aucun", "boite", "bandeau"]},
        "fond_vert": {"type": "boolean"},
        "son": {"type": "boolean"}},
        "required": ["media", "effet", "texte", "phrase", "duree", "position", "taille", "entree", "fond_vert", "son"]}})
}

const ENTREES: &[&str] = &["fondu", "splash", "zoom", "secousse", "glisse_gauche", "glisse_droite", "glisse_haut", "glisse_bas", "machine", "aucune"];

fn schema_discussion() -> Value {
    json!({
        "type": "object",
        "properties": {
            "reponse": {"type": "string"},
            "reglages": reglages::schema_llm(),
            "phrases": {"type": "array", "items": {"type": "object", "properties": {
                "id": {"type": "integer"},
                "garder": {"type": "boolean"},
                "regime": {"type": "string", "enum": REGIMES},
                "cadre": {"type": "string", "enum": CADRES}},
                "required": ["id", "garder", "regime", "cadre"]}},
            "ajouter_incrustations": schema_incrustations(),
            "retirer_incrustations": {"type": "array", "items": {"type": "string"}},
            "remonter": {"type": "boolean"}
        },
        "required": ["reponse", "reglages", "phrases", "ajouter_incrustations", "retirer_incrustations", "remonter"]
    })
}

pub const CONSIGNE_DISCUSSION: &str = "Tu es EDIVID, l'assistant de montage vidéo. Tu parles avec la personne qui monte sa vidéo \
YouTube. Tu réponds en français, en deux à quatre phrases simples, sans jargon technique : tu dis ce que tu as fait et, en une \
phrase, pourquoi c'est un bon choix de montage. Si la demande est floue, tu proposes une option concrète.

Tu peux agir sur le montage en remplissant les champs de ta réponse :
- reglages : seulement les réglages à changer (valeurs permises indiquées), {} sinon ;
- phrases : pour chaque phrase à changer, son état complet voulu (garder, régime, cadre) par son numéro ; recopie ce qui \
ne change pas ;
- ajouter_incrustations : poser sur une phrase un média de la médiathèque (champ media = son nom exact), un effet intégré \
(\"secousse\", \"noir_blanc\" ; media vide) ou un texte à l'écran (champ texte ; media et effet vides), avec une durée en \
secondes, une position, une taille (0,1 à 1), un effet d'entrée (fondu, splash, glisse_gauche, glisse_droite, glisse_haut, \
machine à écrire, aucune) ; pour un texte, couleur et fond (aucun, boite, bandeau) ; fond_vert à true si le média a un fond \
vert à retirer ; son à true pour garder le son d'une vidéo ;
- retirer_incrustations : identifiants des incrustations à enlever ;
- la musique de fond se choisit par le réglage musique (nom exact d'un son de la médiathèque) et volume_musique \
(« discrète » : 10 à 15 ; « présente » : 30 à 40) ; jamais par une incrustation ;
- remonter : true seulement si la demande touche la structure entière (refaire le montage, autre durée, autre ton) : le LLM \
remontera toute la vidéo avec les nouveaux réglages. Un simple changement de réglage ou de phrase ne demande pas de remonter.
Tu ne dis jamais que tu as fait une chose que tu n'as pas mise dans les champs. Après tes changements, un nouvel aperçu se \
prépare tout seul : dis-le si tu as changé quelque chose.";

fn contexte(p: &Projet, ps: &[Phrase]) -> String {
    let decisions: HashMap<&str, &Decision> =
        p.montage.as_ref().map(|m| m.phrases.iter().map(|d| (d.cle.as_str(), d)).collect()).unwrap_or_default();
    let phrases = ps
        .iter()
        .enumerate()
        .map(|(i, ph)| match decisions.get(ph.cle.as_str()) {
            Some(d) => format!("[{i}] {} {} {} | {}", if d.garder { "gardée" } else { "COUPÉE" }, d.regime, d.cadre, ph.texte),
            None => format!("[{i}] (pas encore montée) | {}", ph.texte),
        })
        .collect::<Vec<_>>()
        .join("\n");
    let medias = if p.medias.is_empty() {
        "(vide)".to_string()
    } else {
        p.medias.iter().map(|m| format!("- {} ({})", m.nom, m.genre)).collect::<Vec<_>>().join("\n")
    };
    let rang: HashMap<&str, usize> = ps.iter().enumerate().map(|(i, ph)| (ph.cle.as_str(), i)).collect();
    let incrustations = if p.incrustations.is_empty() {
        "(aucune)".to_string()
    } else {
        p.incrustations
            .iter()
            .map(|i| {
                let quoi = if i.effet.is_empty() {
                    p.medias.iter().find(|m| m.id == i.media).map(|m| m.nom.clone()).unwrap_or_default()
                } else {
                    i.effet.clone()
                };
                format!("- id {} : {quoi} sur la phrase {} ({} s, {})", i.id,
                        rang.get(i.phrase.as_str()).map(|r| r.to_string()).unwrap_or("?".into()), i.duree, i.position)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let notes = p.montage.as_ref().map(|m| m.notes.join(" ")).unwrap_or_default();
    let numero = |cle: &str| rang.get(cle).map(|r| r.to_string()).unwrap_or("?".into());
    let accroche = p.montage.as_ref().map(|m| m.accroche.iter().map(|c| format!("[{}]", numero(c))).collect::<Vec<_>>().join(" "))
        .unwrap_or_default();
    let parties = p.montage.as_ref().map(|m| m.chapitres.iter().map(|c| format!("« {} » dès [{}]", c.titre, numero(&c.cle)))
        .collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let consignes = if p.consignes.trim().is_empty() { "(aucune)".to_string() } else { p.consignes.trim().to_string() };
    format!("RÉGLAGES ACTUELS :\n{}\n\nCONSIGNES DE LA PERSONNE : {consignes}\n\nMÉDIATHÈQUE :\n{medias}\n\n\
             INCRUSTATIONS :\n{incrustations}\n\nACCROCHE CHOISIE PAR LE LLM : {accroche}\nPARTIES : {parties}\n\
             NOTES DU DERNIER MONTAGE : {notes}\n\nPHRASES :\n{phrases}",
            reglages::pour_llm(&p.reglages))
}

pub async fn discuter(etat: &EtatPartage, p: &Projet, ps: &[Phrase], message: &str) -> Result<Value> {
    let historique = p
        .discussion
        .iter()
        .rev()
        .take(8)
        .rev()
        .map(|e| format!("{} : {}", if e.role == "moi" { "PERSONNE" } else { "EDIVID" }, e.texte))
        .collect::<Vec<_>>()
        .join("\n");
    let contenu = format!("{}\n\nCONVERSATION RÉCENTE :\n{historique}\n\nNOUVEAU MESSAGE DE LA PERSONNE :\n{message}",
                          contexte(p, ps));
    appeler(etat, &p.id, CONSIGNE_DISCUSSION, &contenu, &schema_discussion(), false).await
}

// ---------------------------------------------------------------- commentaire sur un instant

pub const CONSIGNE_COMMENTAIRE: &str = "Tu es EDIVID, l'assistant de montage vidéo. La personne a mis l'aperçu en pause à un \
instant précis et décrit ce qu'elle veut corriger à ce moment-là. Tu réponds en français simple.

1. reformulation : en une ou deux phrases, ce que tu as compris, en commençant par « Si je comprends bien, ». Sois concret : \
quel moment, quel changement, avec les mots de la personne (si elle dit splash, écris splash). Ta reformulation et tes \
actions disent exactement la même chose.
2. de, a : la plage de phrases (numéros) sur laquelle porte ta correction. Reste au plus près de l'instant commenté : en général \
la phrase en cours, parfois une ou deux autour. Ne touche à rien d'autre.
3. Les actions de la correction, limitées à cette plage :
- phrases : pour CHAQUE phrase à modifier, son état complet voulu après correction : garder (true/false), régime \
(respiration, rafale, impact), cadre (large, moyen, visage, yeux) ; recopie tel quel ce qui ne change pas. Vocabulaire : \
« zoom serré », « gros plan », « zoome » = cadre \"visage\" et régime \"impact\" ; « sur les yeux », « sur le regard » = \
cadre \"yeux\" et régime \"impact\" ; « dézoome », « plan large » = cadre \"large\" ; « coupe », « enlève » = garder false ; \
« laisse respirer » = régime \"respiration\" ; « accélère » = régime \"rafale\" ;
- ajouter_incrustations : un élément par ligne, posé sur une phrase de la plage, avec decalage (secondes après le début \
de la phrase), durée en secondes, position, taille entre 0,1 et 1 (0,3 petit, 0,5 moyen, 0,8 grand). Trois sortes, jamais \
mélangées : un TEXTE (champ texte rempli, media et effet vides), un MÉDIA de la médiathèque (media = nom exact, texte et \
effet vides), ou un EFFET D'IMAGE (effet = secousse ou noir_blanc, texte et media vides). L'effet d'entrée (entree) reprend le \
mot de la personne : splash, fondu, glisse_gauche, glisse_droite, glisse_haut, machine (machine à écrire), aucune. \
Positions : « au-dessus de sa tête », « en haut » = haut ; « en bas » = bas ; « au centre » = centre ; coins = haut_gauche, \
haut_droite, bas_gauche, bas_droite ; « plein écran » = plein. Pour un texte : couleur (blanc, jaune, noir) et fond \
(aucun, boite, bandeau) ;
- retirer_incrustations : identifiants d'incrustations de la plage ;
- reglages : seulement si la demande est vraiment globale (dis-le dans la reformulation), sinon {}.
4. possible : false si la demande dépasse ces outils ; explique alors dans explication ce que tu peux proposer à la place.
5. explication : une phrase qui dit pourquoi cette correction répond à la demande.
Ne prétends jamais faire ce que tes actions ne font pas.";

fn schema_commentaire() -> Value {
    json!({
        "type": "object",
        "properties": {
            "reformulation": {"type": "string"},
            "possible": {"type": "boolean"},
            "de": {"type": "integer"},
            "a": {"type": "integer"},
            "explication": {"type": "string"},
            "reglages": reglages::schema_llm(),
            "phrases": {"type": "array", "items": {"type": "object", "properties": {
                "id": {"type": "integer"},
                "garder": {"type": "boolean"},
                "regime": {"type": "string", "enum": REGIMES},
                "cadre": {"type": "string", "enum": CADRES}},
                "required": ["id", "garder", "regime", "cadre"]}},
            "ajouter_incrustations": schema_incrustations(),
            "retirer_incrustations": {"type": "array", "items": {"type": "string"}}
        },
        "required": ["reformulation", "possible", "de", "a", "explication", "reglages", "phrases", "ajouter_incrustations",
                     "retirer_incrustations"]
    })
}

/// Propose une correction pour un instant précis ; tient compte de la proposition précédente si la personne corrige.
pub async fn commenter(etat: &EtatPartage, p: &Projet, ps: &[Phrase], numero: usize, instant: &str, texte: &str,
                       precedente: Option<&Value>) -> Result<Value> {
    let ph = &ps[numero];
    let decisions: HashMap<&str, &Decision> =
        p.montage.as_ref().map(|m| m.phrases.iter().map(|d| (d.cle.as_str(), d)).collect()).unwrap_or_default();
    let autour = ps
        .iter()
        .enumerate()
        .skip(numero.saturating_sub(5))
        .take(11)
        .map(|(i, x)| {
            let etat_phrase = decisions.get(x.cle.as_str())
                .map(|d| format!("{} {} {}", if d.garder { "gardée" } else { "COUPÉE" }, d.regime, d.cadre))
                .unwrap_or_else(|| "pas montée".into());
            let incs: Vec<String> = p.incrustations.iter().filter(|inc| inc.phrase == x.cle).map(|inc| {
                let quoi = if !inc.texte.is_empty() { format!("texte « {} »", inc.texte) } else if !inc.effet.is_empty() { inc.effet.clone() }
                    else { p.medias.iter().find(|m| m.id == inc.media).map(|m| m.nom.clone()).unwrap_or_default() };
                format!("[incrustation {} : {quoi}]", inc.id)
            }).collect();
            format!("{}[{i}] {:.1}–{:.1}s | {etat_phrase} | {}{}", if i == numero { "→ " } else { "  " }, x.t0, x.t1, x.texte,
                    if incs.is_empty() { String::new() } else { format!(" {}", incs.join(" ")) })
        })
        .collect::<Vec<_>>()
        .join("\n");
    let medias = if p.medias.is_empty() { "(vide)".to_string() }
        else { p.medias.iter().map(|m| format!("- {} ({})", m.nom, m.genre)).collect::<Vec<_>>().join("\n") };
    let mut contenu = format!(
        "RÉGLAGES ACTUELS :\n{}\n\nCONSIGNES DE LA PERSONNE : {}\n\nMÉDIATHÈQUE :\n{medias}\n\n\
         INSTANT COMMENTÉ : {instant} de la vidéo, pendant la phrase [{numero}] : « {} »\n\n\
         PHRASES AUTOUR DE L'INSTANT (→ = phrase en cours) :\n{autour}\n\nCOMMENTAIRE DE LA PERSONNE :\n{texte}",
        reglages::pour_llm(&p.reglages),
        if p.consignes.trim().is_empty() { "(aucune)" } else { p.consignes.trim() },
        ph.texte
    );
    if let Some(prec) = precedente {
        contenu.push_str(&format!(
            "\n\nTA PROPOSITION PRÉCÉDENTE (la personne la corrige avec le commentaire ci-dessus) :\n\
             commentaire d'origine : {}\nreformulation : {}\nactions : {}",
            prec["texte"].as_str().unwrap_or(""), prec["reformulation"].as_str().unwrap_or(""), prec["actions"]
        ));
    }
    // Règle de l'orchestrateur : une première proposition va vite ; une correction demande réflexion.
    appeler(etat, &p.id, CONSIGNE_COMMENTAIRE, &contenu, &schema_commentaire(), precedente.is_some()).await
}
