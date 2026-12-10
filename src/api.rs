//! API HTTP de l'interface.

use std::collections::HashMap;
use std::convert::Infallible;

use anyhow::anyhow;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{middleware, Json, Router};
use futures_util::{Stream, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::AsyncWriteExt;
use tokio_stream::wrappers::BroadcastStream;
use tower_http::services::{ServeDir, ServeFile};

use crate::acces;
use crate::bibliotheque;
use crate::courriel;
use crate::decoupe;
use crate::drive;
use crate::google;
use crate::jeux;
use crate::parametres;
use crate::postprod::{self, PostProd};
use crate::youtube;
use crate::etat::EtatPartage;
use crate::llm;
use crate::modele::{maintenant, nouvel_id, Decision, Echange, EtatRush, Generique, Habillage, Incrustation, Media, Montage, Projet,
                    Rush, Sequence};
use crate::reglages;
use crate::rendu;
use crate::travaux::Genre;

pub struct Erreur(StatusCode, String);

impl IntoResponse for Erreur {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"erreur": self.1}))).into_response()
    }
}

impl From<anyhow::Error> for Erreur {
    fn from(e: anyhow::Error) -> Self {
        Erreur(StatusCode::BAD_REQUEST, format!("{e:#}"))
    }
}

fn refus(message: impl Into<String>) -> Erreur {
    Erreur(StatusCode::BAD_REQUEST, message.into())
}

type Reponse = Result<Json<Value>, Erreur>;

pub fn routes(etat: EtatPartage) -> Router {
    let web = etat.cfg.racine.join("web");
    let televersement = Router::new()
        .route("/api/projets/{id}/rushs", put(televerser_rush))
        .route("/api/projets/{id}/medias", put(televerser_media))
        .route("/api/sauvegardes", put(importer_sauvegarde))
        .layer(DefaultBodyLimit::max(TELEVERSEMENT_MAX as usize));
    Router::new()
        .route("/api/session", get(acces::voir_session))
        .route("/api/connexion", post(acces::connexion))
        .route("/api/deconnexion", post(acces::deconnexion))
        .route("/api/google/connexion", get(google::aller))
        .route("/api/google/retour", get(google::revenir))
        .route("/api/comptes", post(changer_compte))
        .route("/api/comptes/{email}", delete(retirer_compte))
        .route("/api/catalogue", get(catalogue))
        .route("/api/etat", get(etat_general))
        .route("/api/projets", get(liste_projets).post(creer_projet))
        .route("/api/projets/{id}", get(voir_projet).delete(supprimer_projet).patch(renommer_projet))
        .route("/api/projets/{id}/rushs/ordre", post(ordonner_rushs))
        .route("/api/projets/{id}/rushs/{rid}", delete(supprimer_rush))
        .route("/api/projets/{id}/rushs/{rid}/relancer", post(relancer_rush))
        .route("/api/projets/{id}/rushs/{rid}/fiche", get(voir_fiche_rush).post(changer_fiche_rush))
        .route("/api/projets/{id}/medias/{mid}", get(fichier_media).put(remplacer_media).delete(supprimer_media))
        .route("/api/projets/{id}/reglages", post(changer_reglages))
        .route("/api/projets/{id}/phrase", post(changer_phrase))
        .route("/api/projets/{id}/accroche", post(changer_accroche))
        .route("/api/projets/{id}/chapitre", post(changer_chapitre))
        .route("/api/projets/{id}/fusion", post(fusionner))
        .route("/api/projets/{id}/coupure", post(couper_phrase))
        .route("/api/projets/{id}/incrustations", post(ajouter_incrustation))
        .route("/api/projets/{id}/incrustations/{iid}", delete(retirer_incrustation).post(modifier_incrustation))
        .route("/api/projets/{id}/commentaire", post(commenter))
        .route("/api/projets/{id}/commentaire/{pid}/valider", post(valider_commentaire))
        .route("/api/projets/{id}/commentaire/{pid}", delete(annuler_commentaire))
        .route("/api/projets/{id}/programme", get(programme))
        .route("/api/projets/{id}/rushs/{rid}/video", get(video_origine))
        .route("/api/projets/{id}/monter", post(monter))
        .route("/api/projets/{id}/apercu", post(apercu))
        .route("/api/projets/{id}/rendu", post(rendu_final))
        .route("/api/projets/{id}/discussion", post(discuter))
        .route("/api/projets/{id}/sorties/{nom}", get(fichier_sortie))
        .route("/api/projets/{id}/evenements", get(evenements))
        .route("/api/projets/{id}/consignes", post(changer_consignes))
        .route("/api/projets/{id}/coulisses", get(coulisses))
        .route("/api/projets/{id}/drive", post(envoyer_drive))
        .route("/api/parametres", get(voir_parametres).post(changer_parametres))
        .route("/api/parametres/courriel/essai", post(essai_courriel))
        .route("/api/parametres/drive/verifier", post(verifier_drive))
        .route("/api/parametres/drive/maintenant", post(passage_drive))
        .route("/api/postprod/looks", get(looks))
        .route("/api/postprod/lut", get(table_couleurs))
        .route("/api/son/ambiances", get(ambiances))
        .route("/api/son/lieu/{nom}", get(lieu_son))
        .route("/api/projets/{id}/son/direct", get(son_direct))
        // Elles lancent un calcul (processeur ou carte) : POST, jamais un simple lien qu'une page tierce suivrait.
        .route("/api/projets/{id}/son/niveau", post(son_niveau))
        .route("/api/projets/{id}/son/reference", post(son_reference))
        .route("/api/projets/{id}/son/essai", post(essai_son))
        .route("/api/projets/{id}/plan/qualite", post(plan_qualite))
        .route("/api/projets/{id}/stockage", get(voir_stockage))
        .route("/api/projets/{id}/dossier", get(voir_dossier))
        .route("/api/projets/{id}/stockage/{cle}", delete(liberer_stockage))
        .route("/api/projets/{id}/postprod", post(changer_postprod))
        .route("/api/projets/{id}/postprod/image", get(image_postprod))
        .route("/api/projets/{id}/correction", post(corriger_phrase))
        .route("/api/projets/{id}/remplacer", post(remplacer_partout))
        .route("/api/projets/{id}/export", post(lancer_export))
        .route("/api/projets/{id}/exports/{eid}", delete(retirer_export))
        .route("/api/projets/{id}/youtube/proposer", post(proposer_youtube))
        .route("/api/projets/{id}/youtube", post(publier_youtube))
        .route("/api/bibliotheque", get(voir_bibliotheque).post(ajouter_demande))
        .route("/api/jeux", get(voir_jeux).post(ajouter_jeu))
        .route("/api/jeux/{jid}", delete(retirer_jeu))
        .route("/api/projets/{id}/jeux/{jid}", post(appliquer_jeu))
        .route("/api/projets/{id}/habillage", post(changer_habillage))
        .route("/api/projets/{id}/generique", post(changer_generique))
        .route("/api/projets/{id}/habillage", get(voir_rayons))
        .route("/api/projets/{id}/fiche", post(changer_fiche))
        .route("/api/projets/{id}/sauvegarde", get(voir_sauvegarde))
        .route("/api/projets/{id}/sauvegarde.zip", get(telecharger_sauvegarde))
        .route("/api/projets/{id}/vignettes", get(voir_vignettes).post(fabriquer_vignettes))
        .route("/api/projets/{id}/vignettes/titrer", post(titrer_vignettes))
        .route("/api/projets/{id}/vignettes/{nom}", get(fichier_vignette))
        .route("/api/drive/parcourir", get(parcourir_drive))
        .route("/api/projets/{id}/drive/importer", post(importer_drive))
        .route("/api/bibliotheque/{did}", delete(retirer_demande))
        .merge(televersement)
        .nest_service("/polices", ServeDir::new(etat.cfg.racine.join("modeles").join("polices")))
        .nest_service("/habillage", ServeDir::new(crate::rayons::racine_commune(&etat.cfg.donnees)))
        .fallback_service(ServeDir::new(&web).fallback(ServeFile::new(web.join("index.html"))))
        .layer(middleware::from_fn_with_state(etat.clone(), acces::garde))
        .with_state(etat)
}

async fn catalogue() -> Json<Value> {
    Json(reglages::catalogue_json())
}

async fn etat_general(State(etat): State<EtatPartage>) -> Json<Value> {
    Json(json!({
        "file": etat.file.visibles(),
        "llm": etat.carte.etat_llm().await,
        "modele": etat.cfg.modele_llm,
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

async fn liste_projets(State(etat): State<EtatPartage>) -> Json<Value> {
    let projets = etat.projets.lock().await;
    let mut v: Vec<&Projet> = projets.values().collect();
    v.sort_by(|a, b| b.cree.cmp(&a.cree));
    Json(json!(v.iter().map(|p| json!({"id": p.id, "nom": p.nom, "cree": p.cree, "rushs": p.rushs.len(),
        "monte": p.montage.is_some(), "rendu": p.rendu.is_some(), "origine": p.origine,
        "drive": p.depot_drive.is_some(), "sauvegarde": p.sauvegarde.as_ref().map(|s| &s.quand)})).collect::<Vec<_>>()))
}

#[derive(Deserialize)]
struct Nom {
    nom: String,
}

async fn creer_projet(State(etat): State<EtatPartage>, entetes: axum::http::HeaderMap, Json(n): Json<Nom>) -> Reponse {
    let nom = n.nom.trim();
    // La bibliothèque d'habillage du projet : celle de la personne connectée, sinon celle du compte principal.
    let proprietaire = match acces::session(&etat, &entetes).await.and_then(|s| s.email) {
        Some(e) => e,
        None => etat.proprietaire_par_defaut().await,
    };
    let p = Projet {
        id: nouvel_id(),
        nom: if nom.is_empty() { "Nouveau projet".into() } else { nom.chars().take(80).collect() },
        cree: maintenant(),
        rushs: vec![],
        medias: vec![],
        reglages: reglages::defauts(),
        montage: None,
        incrustations: vec![],
        discussion: vec![],
        apercu: None,
        rendu: None,
        consignes: String::new(),
        auto: None,
        notifier_montage: false,
        depot_drive: None,
        origine: String::new(),
        compte: String::new(),
        postprod: Default::default(),
        corrections: Default::default(),
        fusions: vec![],
        coupures: Default::default(),
        exports: vec![],
        habillage: vec![],
        generique: Default::default(),
        fiche: Default::default(),
        proprietaire,
        sauvegarde: None,
    };
    etat.enregistrer(&p).await?;
    let id = p.id.clone();
    etat.projets.lock().await.insert(id.clone(), p);
    Ok(Json(json!({"id": id})))
}

async fn renommer_projet(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(n): Json<Nom>) -> Reponse {
    let nom: String = n.nom.trim().chars().take(80).collect();
    if nom.is_empty() {
        return Err(refus("le nom est vide"));
    }
    etat.modifier(&id, |p| p.nom = nom).await?;
    Ok(Json(json!({})))
}

/// Les vidéos produites du projet (rendu final, exports, aperçu), pour la page « Dossier » : nom, genre, taille, date.
/// Les pistes et fichiers internes (fond, générique, niveaux, extraits) n'y figurent pas.
async fn voir_dossier(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    let dossier = etat.dossier_projet(&id).join("sorties");
    let mut fichiers = Vec::new();
    if let Ok(mut lus) = tokio::fs::read_dir(&dossier).await {
        while let Ok(Some(e)) = lus.next_entry().await {
            let nom = e.file_name().to_string_lossy().into_owned();
            if !nom.ends_with(".mp4") || nom.starts_with("qualite-") {
                continue;
            }
            let Ok(m) = e.metadata().await else { continue };
            let genre = if nom.starts_with("rendu-") {
                "Vidéo finale"
            } else if nom.starts_with("export-youtube") {
                "Export YouTube"
            } else if nom.starts_with("export-leger") {
                "Export léger"
            } else if nom.starts_with("export-max") {
                "Archive"
            } else if nom.starts_with("apercu-") {
                "Aperçu"
            } else {
                "Vidéo"
            };
            // Un export YouTube ou archive est un lien vers le rendu final : il porte la date du rendu ; on prend la sienne.
            let date = p.exports.iter().find(|x| x.fichier == nom).map(|x| x.cree.clone())
                .unwrap_or_else(|| m.modified().ok().map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339()).unwrap_or_default());
            fichiers.push(json!({"nom": nom, "genre": genre, "taille": m.len(), "date": date}));
        }
    }
    fichiers.sort_by(|a, b| b["date"].as_str().cmp(&a["date"].as_str()));
    Ok(Json(json!({"projet": p.nom, "chemin": dossier.to_string_lossy(), "fichiers": fichiers})))
}

async fn voir_stockage(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    let e = etat.clone();
    Ok(Json(tokio::task::spawn_blocking(move || crate::stockage::bilan(&e, &p)).await.map_err(|e| anyhow!("{e}"))?))
}

async fn liberer_stockage(State(etat): State<EtatPartage>, Path((id, cle)): Path<(String, String)>) -> Reponse {
    if etat.file.occupe(&id) {
        return Err(refus("un travail est en cours sur ce projet : attendez sa fin"));
    }
    let p = etat.projet(&id).await?;
    let e = etat.clone();
    let octets = tokio::task::spawn_blocking(move || crate::stockage::liberer(&e, &p, &cle)).await.map_err(|e| anyhow!("{e}"))??;
    Ok(Json(json!({"libere": octets})))
}

/// Supprime le projet ; ses médias rejoignent d'abord la bibliothèque de son propriétaire.
async fn supprimer_projet(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let verses = crate::sauvegarde::supprimer(&etat, &id).await.map_err(|e| refus(format!("{e:#}")))?;
    Ok(Json(json!({"medias_verses": verses})))
}

async fn voir_sauvegarde(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    Ok(Json(crate::sauvegarde::infos(&etat, &id).await?))
}

async fn telecharger_sauvegarde(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Result<Response, Erreur> {
    Ok(crate::sauvegarde::telecharger(&etat, &id).await?)
}

/// Reçoit le zip d'une sauvegarde et en fait un nouveau projet.
async fn importer_sauvegarde(State(etat): State<EtatPartage>, requete: Request) -> Reponse {
    let archive = etat.cfg.donnees.join("imports").join(format!("{}.zip", nouvel_id()));
    let res = async {
        ecrire_corps(requete.into_body(), &archive).await?;
        crate::sauvegarde::importer(&etat, &archive).await
    }
    .await;
    let _ = tokio::fs::remove_file(&archive).await;
    let id = res.map_err(|e| refus(format!("{e:#}")))?;
    Ok(Json(json!({"id": id})))
}

async fn voir_projet(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    let analyses = etat.analyses_du_projet(&p).await.unwrap_or_default();
    let proxys: Vec<String> = p.rushs.iter().filter(|r| etat.dossier_travail(&id, &r.id).join("proxy.mp4").exists())
        .map(|r| r.id.clone()).collect();
    Ok(Json(vue_projet(&p, &analyses, &proxys, etat.file.occupe(&id))))
}

/// Ce que l'interface reçoit d'un projet : le projet, ses phrases (décision, mots minutés), l'état de l'aperçu.
pub fn vue_projet(p: &Projet, analyses: &[(String, std::sync::Arc<crate::modele::Analyse>)], proxys: &[String], occupe: bool) -> Value {
    let ps = decoupe::phrases_projet(p, analyses);
    let decisions: HashMap<&str, &Decision> =
        p.montage.as_ref().map(|m| m.phrases.iter().map(|d| (d.cle.as_str(), d)).collect()).unwrap_or_default();
    let phrases: Vec<Value> = ps
        .iter()
        .enumerate()
        .map(|(i, ph)| json!({"n": i, "cle": ph.cle, "rush": ph.rush, "t0": ph.t0, "t1": ph.t1, "texte": ph.texte,
                              "decision": decisions.get(ph.cle.as_str()), "fusionnees": ph.fusionnees,
                              // Minutage des mots (début, fin, mot) : le texte suit la lecture mot à mot.
                              "mots": ph.mots.iter().map(|m| json!([(m.t0 * 100.0).round() / 100.0, (m.t1 * 100.0).round() / 100.0, m.mot]))
                                  .collect::<Vec<_>>()}))
        .collect();
    let empreinte = crate::rendu::empreinte(p);
    let tous_prets = !p.rushs.is_empty() && p.rushs.iter().all(|r| r.etat == EtatRush::Pret);
    json!({
        "proxys": proxys,
        "projet": p,
        "phrases": phrases,
        "pret_a_monter": tous_prets,
        "occupe": occupe,
        // Un aperçu fait avant le dernier changement n'est plus à jour (avant ce champ : null, inconnu).
        "apercu_a_jour": p.apercu.as_ref().and_then(|s| s.rapport["empreinte"].as_str()).map(|e| e == empreinte),
        // Vidéo finale faite avant le dernier changement (ou avant ce champ) : à refaire avant d'exporter.
        "rendu_a_jour": p.rendu.as_ref().map(|s| s.rapport["empreinte_finale"].as_str() == Some(crate::rendu::empreinte_finale(p).as_str())),
    })
}

#[derive(Deserialize)]
struct NomFichier {
    nom: String,
}

fn extension(nom: &str) -> String {
    nom.rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .filter(|e| e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "bin".into())
}

/// Écrit le corps de la requête dans un fichier, au fil de l'eau.
/// Plus gros fichier accepté (une heure de rush iPhone 4K pèse environ 45 Go).
const TELEVERSEMENT_MAX: u64 = 64 << 30;
/// Place à laisser libre sur le disque des données : le fichier de travail et les rendus en ont besoin.
const RESERVE_DISQUE: u64 = 50 << 30;

/// Octets libres sur le disque qui porte `dossier` (df).
async fn place_libre(dossier: &std::path::Path) -> Option<u64> {
    let sortie = tokio::process::Command::new("df").args(["-B1", "--output=avail"]).arg(dossier).output().await.ok()?;
    String::from_utf8_lossy(&sortie.stdout).lines().nth(1)?.trim().parse().ok()
}

async fn ecrire_corps(corps: Body, chemin: &std::path::Path) -> anyhow::Result<u64> {
    let dossier = chemin.parent().unwrap();
    tokio::fs::create_dir_all(dossier).await?;
    let libre = place_libre(dossier).await.unwrap_or(u64::MAX);
    if libre < RESERVE_DISQUE {
        anyhow::bail!("disque presque plein ({} Go libres) : libérez de la place (fichiers de travail, anciens rendus)", libre >> 30);
    }
    let plafond = TELEVERSEMENT_MAX.min(libre - RESERVE_DISQUE);
    let mut f = tokio::fs::File::create(chemin).await?;
    let mut flux = corps.into_data_stream();
    let mut taille = 0u64;
    while let Some(morceau) = flux.next().await {
        let morceau = morceau.map_err(|e| anyhow!("téléversement interrompu : {e}"))?;
        taille += morceau.len() as u64;
        if taille > plafond {
            anyhow::bail!("fichier trop gros pour la place disponible (plafond {} Go)", plafond >> 30);
        }
        f.write_all(&morceau).await?;
    }
    f.flush().await?;
    Ok(taille)
}

async fn televerser_rush(State(etat): State<EtatPartage>, Path(id): Path<String>, Query(q): Query<NomFichier>,
                         requete: Request) -> Reponse {
    etat.projet(&id).await?;
    let rid = nouvel_id();
    let fichier = format!("{rid}.{}", extension(&q.nom));
    let chemin = etat.dossier_projet(&id).join("rushs").join(&fichier);
    let taille = match ecrire_corps(requete.into_body(), &chemin).await {
        Ok(t) => t,
        Err(e) => {
            let _ = tokio::fs::remove_file(&chemin).await;
            return Err(e.into());
        }
    };
    let rush = Rush { id: rid.clone(), nom: q.nom.chars().take(120).collect(), fichier, taille, etat: EtatRush::Televerse,
                      erreur: None, source: None, fiche: Default::default() };
    etat.modifier(&id, |p| p.rushs.push(rush)).await?;
    etat.file.ajouter(&etat, &id, Genre::Preparer(rid.clone()));
    Ok(Json(json!({"id": rid})))
}

#[derive(Deserialize)]
struct Ordre {
    ids: Vec<String>,
}

async fn ordonner_rushs(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(o): Json<Ordre>) -> Reponse {
    etat.modifier(&id, |p| {
        p.rushs.sort_by_key(|r| o.ids.iter().position(|x| x == &r.id).unwrap_or(usize::MAX));
    })
    .await?;
    Ok(Json(json!({})))
}

/// Fiche d'un rush, avec la plage automatique (entrée et sortie de champ retirées) et la plage effective.
async fn voir_fiche_rush(State(etat): State<EtatPartage>, Path((id, rid)): Path<(String, String)>) -> Reponse {
    let p = etat.projet(&id).await?;
    let r = p.rushs.iter().find(|r| r.id == rid).ok_or_else(|| anyhow!("rush introuvable"))?;
    let analyses = etat.analyses_du_projet(&p).await?;
    let a = analyses.iter().find(|(x, _)| x == &rid).map(|(_, a)| a.clone());
    let (auto, effective) = match &a {
        Some(a) => (Some(decoupe::plage_auto(a)), Some(decoupe::plage(&r.fiche, a))),
        None => (None, None),
    };
    Ok(Json(json!({
        "fiche": r.fiche,
        "auto": auto.map(|(d, f)| json!({"debut": d, "fin": f})),
        "effective": effective.map(|(d, f)| json!({"debut": d, "fin": f})),
        "duree": a.as_ref().map(|a| a.duree),
    })))
}

async fn changer_fiche_rush(State(etat): State<EtatPartage>, Path((id, rid)): Path<(String, String)>,
                            Json(mut f): Json<crate::modele::FicheRush>) -> Reponse {
    for v in f.rognage.iter_mut() {
        if !v.is_finite() {
            return Err(refus("rognage invalide"));
        }
        *v = v.clamp(0.0, 0.45);
    }
    let propre = |t: Option<f64>| t.filter(|t| t.is_finite() && *t >= 0.0);
    f.debut = propre(f.debut);
    f.fin = propre(f.fin);
    if let (Some(d), Some(e)) = (f.debut, f.fin) {
        if e <= d + 0.5 {
            return Err(refus("la fin doit venir après le début"));
        }
    }
    let p0 = etat.projet(&id).await?;
    let analyses = etat.analyses_du_projet(&p0).await?;
    if let Some((_, a)) = analyses.iter().find(|(r, _)| r == &rid) {
        if f.debut.is_some_and(|d| d >= a.duree - 0.5) {
            return Err(refus("le début dépasse la durée du rush"));
        }
    }
    let trouve = etat.modifier(&id, |p| {
        let avant = decoupe::phrases_projet(p, &analyses);
        if !p.rushs.iter_mut().find(|r| r.id == rid).map(|r| r.fiche = f).is_some() {
            return false;
        }
        // La plage change les mots en tête ou en queue des phrases du bord : les choix notés par rang (mots
        // retirés, forcés, en emphase) suivent leur mot, retrouvé par son instant.
        let apres = decoupe::phrases_projet(p, &analyses);
        if let Some(m) = p.montage.as_mut() {
            for d in m.phrases.iter_mut() {
                let (Some(x), Some(y)) = (avant.iter().find(|ph| ph.cle == d.cle), apres.iter().find(|ph| ph.cle == d.cle)) else { continue };
                if x.mots.len() == y.mots.len() && x.mots.first().map(|m| m.t0) == y.mots.first().map(|m| m.t0) {
                    continue;
                }
                let suivre = |v: &Vec<usize>| v.iter().filter_map(|&i| x.mots.get(i))
                    .filter_map(|mx| y.mots.iter().position(|my| (my.t0 - mx.t0).abs() < 0.001 && my.mot == mx.mot))
                    .collect::<Vec<_>>();
                d.masques = suivre(&d.masques);
                d.forces = suivre(&d.forces);
                d.emphase = d.emphase.as_ref().map(suivre);
            }
        }
        true
    }).await?;
    if !trouve {
        return Err(refus("rush introuvable"));
    }
    Ok(Json(json!({})))
}

async fn supprimer_rush(State(etat): State<EtatPartage>, Path((id, rid)): Path<(String, String)>) -> Reponse {
    if etat.file.occupe(&id) {
        return Err(refus("un travail est en cours sur ce projet : attendez sa fin"));
    }
    let fichier = etat
        .modifier(&id, |p| {
            let f = p.rushs.iter().find(|r| r.id == rid).map(|r| r.fichier.clone());
            p.rushs.retain(|r| r.id != rid);
            f
        })
        .await?;
    if let Some(f) = fichier {
        let _ = tokio::fs::remove_file(etat.dossier_projet(&id).join("rushs").join(f)).await;
    }
    let _ = tokio::fs::remove_dir_all(etat.dossier_travail(&id, &rid)).await;
    etat.oublier_analyse(&id, &rid).await;
    Ok(Json(json!({})))
}

async fn relancer_rush(State(etat): State<EtatPartage>, Path((id, rid)): Path<(String, String)>) -> Reponse {
    let p = etat.projet(&id).await?;
    let r = p.rushs.iter().find(|r| r.id == rid).ok_or_else(|| anyhow!("rush introuvable"))?;
    let prepare = etat.dossier_travail(&id, &rid).join("mezz.mkv").exists() && r.source.is_some();
    etat.file.ajouter(&etat, &id, if prepare { Genre::Analyser(rid) } else { Genre::Preparer(rid) });
    Ok(Json(json!({})))
}

async fn televerser_media(State(etat): State<EtatPartage>, Path(id): Path<String>, Query(q): Query<NomFichier>,
                          requete: Request) -> Reponse {
    etat.projet(&id).await?;
    let mid = nouvel_id();
    let fichier = format!("{mid}.{}", extension(&q.nom));
    let chemin = etat.dossier_projet(&id).join("medias").join(&fichier);
    ecrire_corps(requete.into_body(), &chemin).await?;
    let (genre, duree, a_son) = match rendu::sonder_media(&chemin, &q.nom).await {
        Ok(v) => v,
        Err(e) => {
            let _ = tokio::fs::remove_file(&chemin).await;
            return Err(refus(format!("média refusé : {e}")));
        }
    };
    let media = Media { id: mid.clone(), nom: q.nom.chars().take(120).collect(), fichier, genre, duree, a_son };
    etat.modifier(&id, |p| p.medias.push(media)).await?;
    Ok(Json(json!({"id": mid})))
}

/// Remplace le fichier d'un média en gardant son identifiant : tout ce qui l'utilise (habillage, générique,
/// incrustations, musique) prend le nouveau fichier.
async fn remplacer_media(State(etat): State<EtatPartage>, Path((id, mid)): Path<(String, String)>, Query(q): Query<NomFichier>,
                         requete: Request) -> Reponse {
    let p = etat.projet(&id).await?;
    let ancien = p.medias.iter().find(|m| m.id == mid).ok_or_else(|| anyhow!("média introuvable"))?.clone();
    let fichier = format!("{mid}-{}.{}", nouvel_id(), extension(&q.nom));
    let chemin = etat.dossier_projet(&id).join("medias").join(&fichier);
    ecrire_corps(requete.into_body(), &chemin).await?;
    let (genre, duree, a_son) = match rendu::sonder_media(&chemin, &q.nom).await {
        Ok(v) => v,
        Err(e) => {
            let _ = tokio::fs::remove_file(&chemin).await;
            return Err(refus(format!("média refusé : {e}")));
        }
    };
    if genre != ancien.genre && !(["image", "gif"].contains(&genre.as_str()) && ["image", "gif"].contains(&ancien.genre.as_str())) {
        let _ = tokio::fs::remove_file(&chemin).await;
        return Err(refus(format!("remplacez une {} par un fichier du même genre", ancien.genre)));
    }
    let nom: String = q.nom.chars().take(120).collect();
    etat.modifier(&id, |p| {
        if let Some(m) = p.medias.iter_mut().find(|m| m.id == mid) {
            *m = Media { id: mid.clone(), nom, fichier, genre, duree, a_son };
        }
    })
    .await?;
    let _ = tokio::fs::remove_file(etat.dossier_projet(&id).join("medias").join(&ancien.fichier)).await;
    Ok(Json(json!({"id": mid})))
}

async fn fichier_media(State(etat): State<EtatPartage>, Path((id, mid)): Path<(String, String)>, requete: Request)
                       -> Result<Response, Erreur> {
    let p = etat.projet(&id).await?;
    let m = p.medias.iter().find(|m| m.id == mid).ok_or_else(|| anyhow!("média introuvable"))?;
    let chemin = etat.dossier_projet(&id).join("medias").join(&m.fichier);
    Ok(ServeFile::new(chemin).try_call(requete).await.map_err(|e| anyhow!("{e}"))?.into_response())
}

async fn supprimer_media(State(etat): State<EtatPartage>, Path((id, mid)): Path<(String, String)>) -> Reponse {
    let fichier = etat
        .modifier(&id, |p| {
            let f = p.medias.iter().find(|m| m.id == mid).map(|m| m.fichier.clone());
            p.medias.retain(|m| m.id != mid);
            p.incrustations.retain(|i| i.media != mid);
            p.habillage.retain(|h| h.media != mid);
            for s in [&mut p.generique.debut, &mut p.generique.fin] {
                if s.as_ref().is_some_and(|s| s.media == mid && s.genre == "video") {
                    *s = None;
                } else if let Some(s) = s.as_mut().filter(|s| s.media == mid) {
                    s.media.clear();
                }
            }
            if reglages::texte(&p.reglages, "musique") == mid {
                p.reglages.insert("musique".into(), json!(""));
            }
            f
        })
        .await?;
    if let Some(f) = fichier {
        let _ = tokio::fs::remove_file(etat.dossier_projet(&id).join("medias").join(f)).await;
    }
    Ok(Json(json!({})))
}

/// Applique des réglages ; renvoie les libellés de ce qui a changé.
fn appliquer_reglages(p: &mut Projet, changements: &serde_json::Map<String, Value>) -> (Vec<String>, Vec<String>) {
    let mut faits = Vec::new();
    let mut refus = Vec::new();
    for (cle, valeur) in changements {
        let Some(r) = reglages::chercher(cle) else { continue };
        let mut valeur = valeur.clone();
        if matches!(r.genre, reglages::Genre::MediaSon) {
            // Le LLM donne un nom, l'interface un identifiant.
            let v = valeur.as_str().unwrap_or_default().to_string();
            let trouve = p.medias.iter().find(|m| m.genre == "son" && (m.id == v || m.nom.eq_ignore_ascii_case(&v)));
            valeur = match (v.is_empty(), trouve) {
                (true, _) => json!(""),
                (false, Some(m)) => json!(m.id),
                (false, None) => {
                    refus.push(format!("pas de son « {v} » dans la médiathèque"));
                    continue;
                }
            };
        }
        match reglages::valider(cle, &valeur) {
            Ok(v) if p.reglages.get(cle) != Some(&v) => {
                let libelle = match &r.genre {
                    reglages::Genre::Choix(o) => o.iter().find(|(k, _)| Some(*k) == v.as_str()).map(|(_, l)| l.to_string()).unwrap_or_default(),
                    reglages::Genre::Interrupteur => if v.as_bool() == Some(true) { "oui".into() } else { "non".into() },
                    reglages::Genre::Curseur { unite, .. } => format!("{} {unite}", v.as_f64().unwrap_or(0.0).round()),
                    reglages::Genre::MediaSon => p.medias.iter().find(|m| Some(m.id.as_str()) == v.as_str()).map(|m| m.nom.clone())
                        .unwrap_or_else(|| "aucune".into()),
                };
                faits.push(format!("{} → {libelle}", r.titre));
                p.reglages.insert(cle.clone(), v);
            }
            Ok(_) => {}
            Err(e) => refus.push(e),
        }
    }
    faits.extend(reglages::accorder_son(&mut p.reglages));
    (faits, refus)
}

async fn changer_reglages(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(v): Json<Value>) -> Reponse {
    let changements = v.as_object().cloned().unwrap_or_default();
    let (faits, refus_) = etat.modifier(&id, |p| appliquer_reglages(p, &changements)).await?;
    if !refus_.is_empty() && faits.is_empty() {
        return Err(refus(refus_.join(" ; ")));
    }
    Ok(Json(json!({"faits": faits, "refus": refus_})))
}

#[derive(Deserialize)]
struct ChangementPhrase {
    cle: String,
    garder: Option<bool>,
    regime: Option<String>,
    cadre: Option<String>,
    /// « auto » rend la transition au LLM et au réglage général ; « coupe » = aucune.
    #[serde(default)]
    transition: Option<String>,
    /// « auto » rend le mouvement au rythme ; sinon « fixe », « pousse » ou « punch ».
    #[serde(default)]
    mouvement: Option<String>,
    /// Rangs des mots retirés des sous-titres (liste complète).
    #[serde(default)]
    masques: Option<Vec<usize>>,
    /// Rangs des mots en emphase (liste complète, choisie à la main).
    #[serde(default)]
    emphase: Option<Vec<usize>>,
    /// Vrai : l'emphase revient au choix du LLM.
    #[serde(default)]
    emphase_auto: Option<bool>,
    /// Rangs des mots affichés à la main bien que coupés au montage (liste complète).
    #[serde(default)]
    forces: Option<Vec<usize>>,
}

fn montage_par_defaut(ps: &[crate::modele::Phrase], regime: &str) -> Montage {
    Montage {
        cree: maintenant(),
        phrases: ps.iter().map(|p| Decision { cle: p.cle.clone(), garder: true, regime: regime.into(), cadre: "moyen".into(),
                                               transition: None, mots_forts: vec![], transition_choisie: None, mouvement: None, masques: vec![], emphase: None, forces: vec![] }).collect(),
        accroche: vec![],
        accroche_choisie: false,
        chapitres: vec![],
        notes: vec![],
    }
}

fn changer(p: &mut Projet, ps: &[crate::modele::Phrase], c: &ChangementPhrase) -> Option<String> {
    let regime = crate::reglages::regime_par_defaut(&p.reglages);
    let m = p.montage.get_or_insert_with(|| montage_par_defaut(ps, regime));
    if !m.phrases.iter().any(|d| d.cle == c.cle) {
        m.phrases.push(Decision { cle: c.cle.clone(), garder: true, regime: regime.into(), cadre: "moyen".into(),
                                  transition: None, mots_forts: vec![], transition_choisie: None, mouvement: None, masques: vec![], emphase: None, forces: vec![] });
    }
    let d = m.phrases.iter_mut().find(|d| d.cle == c.cle)?;
    let mut faits = Vec::new();
    if let Some(g) = c.garder {
        if d.garder != g {
            d.garder = g;
            faits.push(if g { "rétablie" } else { "coupée" }.to_string());
        }
    }
    if let Some(r) = c.regime.as_ref().filter(|r| ["respiration", "rafale", "impact"].contains(&r.as_str())) {
        if &d.regime != r {
            d.regime = r.clone();
            faits.push(format!("régime {r}"));
        }
    }
    if let Some(k) = c.cadre.as_ref().filter(|k| ["large", "moyen", "visage", "yeux"].contains(&k.as_str())) {
        if &d.cadre != k {
            d.cadre = k.clone();
            faits.push(format!("cadre {k}"));
        }
    }
    // Le régime ne touche jamais au cadre : changer l'un ne doit pas déplacer l'autre.
    if let Some(t) = c.transition.as_ref().filter(|t| ["auto", "coupe", "flash", "fondu", "zoom", "glisse", "glitch"].contains(&t.as_str())) {
        let t = (t != "auto").then(|| t.clone());
        if d.transition_choisie != t {
            faits.push(format!("transition {}", t.as_deref().unwrap_or("automatique")));
            d.transition_choisie = t;
        }
    }
    let nb_mots = ps.iter().find(|ph| ph.cle == c.cle).map(|ph| ph.mots.len()).unwrap_or(0);
    let propre = |v: &Vec<usize>| {
        let mut v: Vec<usize> = v.iter().copied().filter(|i| *i < nb_mots).collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    if let Some(m) = c.masques.as_ref().map(propre) {
        if d.masques != m {
            d.masques = m;
            faits.push("sous-titres ajustés".into());
        }
    }
    if let Some(f) = c.forces.as_ref().map(propre) {
        if d.forces != f {
            d.forces = f;
            faits.push("sous-titres ajustés".into());
        }
    }
    if c.emphase_auto == Some(true) && d.emphase.is_some() {
        d.emphase = None;
        faits.push("emphase du LLM rétablie".into());
    } else if let Some(e) = c.emphase.as_ref().map(propre) {
        if d.emphase.as_ref() != Some(&e) {
            d.emphase = Some(e);
            faits.push("emphase ajustée".into());
        }
    }
    if let Some(m) = c.mouvement.as_ref().filter(|m| ["auto", "fixe", "pousse", "punch"].contains(&m.as_str())) {
        let m = (m != "auto").then(|| m.clone());
        if d.mouvement != m {
            faits.push(format!("mouvement {}", m.as_deref().unwrap_or("selon le rythme")));
            d.mouvement = m;
        }
    }
    (!faits.is_empty()).then(|| faits.join(", "))
}

#[derive(Deserialize)]
struct ChangementAccroche {
    cles: Vec<String>,
}

/// L'accroche choisie à la main, dans l'ordre (vide : pas d'accroche).
async fn changer_accroche(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(c): Json<ChangementAccroche>) -> Reponse {
    let p = etat.projet(&id).await?;
    let ps = decoupe::phrases_projet(&p, &etat.analyses_du_projet(&p).await?);
    let mut cles: Vec<String> = Vec::new();
    for cle in c.cles {
        if !ps.iter().any(|ph| ph.cle == cle) {
            return Err(refus("phrase introuvable"));
        }
        if !cles.contains(&cle) {
            cles.push(cle);
        }
    }
    etat.modifier(&id, |p| {
        if !cles.is_empty() {
            p.reglages.insert("accroche".into(), json!(true));
        }
        let regime = crate::reglages::regime_par_defaut(&p.reglages);
        let m = p.montage.get_or_insert_with(|| montage_par_defaut(&ps, regime));
        m.accroche = cles;
        m.accroche_choisie = true;
    })
    .await?;
    Ok(Json(json!({"fait": true})))
}

#[derive(Deserialize)]
struct ChangementChapitre {
    cle: String,
    /// Titre de la partie qui commence à cette phrase ; vide : plus de partie ici.
    titre: String,
}

async fn changer_chapitre(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(c): Json<ChangementChapitre>) -> Reponse {
    let p = etat.projet(&id).await?;
    let ps = decoupe::phrases_projet(&p, &etat.analyses_du_projet(&p).await?);
    if !ps.iter().any(|ph| ph.cle == c.cle) {
        return Err(refus("phrase introuvable"));
    }
    let titre = c.titre.trim().chars().take(80).collect::<String>();
    etat.modifier(&id, |p| {
        let regime = crate::reglages::regime_par_defaut(&p.reglages);
        let m = p.montage.get_or_insert_with(|| montage_par_defaut(&ps, regime));
        m.chapitres.retain(|x| x.cle != c.cle);
        if !titre.is_empty() {
            m.chapitres.push(crate::modele::Chapitre { cle: c.cle.clone(), titre: titre.clone() });
            // Dans l'ordre de la vidéo.
            let rang: HashMap<&str, usize> = ps.iter().enumerate().map(|(i, ph)| (ph.cle.as_str(), i)).collect();
            m.chapitres.sort_by_key(|x| rang.get(x.cle.as_str()).copied().unwrap_or(usize::MAX));
        }
    })
    .await?;
    Ok(Json(json!({"fait": true})))
}

#[derive(Deserialize)]
struct Fusion {
    cle: String,
    /// « suivante », « precedente » ou « separer ».
    sens: String,
}

/// Soude une phrase à sa voisine (la transcription l'avait coupée en deux), ou sépare une phrase soudée.
async fn fusionner(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(f): Json<Fusion>) -> Reponse {
    let p = etat.projet(&id).await?;
    let analyses = etat.analyses_du_projet(&p).await?;
    let ps = decoupe::phrases_projet(&p, &analyses);
    let i = ps.iter().position(|ph| ph.cle == f.cle).ok_or_else(|| refus("phrase introuvable"))?;
    if f.sens == "separer" {
        let ph = ps[i].clone();
        if ph.fusionnees.is_empty() {
            return Err(refus("cette phrase n'est pas soudée"));
        }
        let mut chaine = vec![ph.cle.clone()];
        chaine.extend(ph.fusionnees[..ph.fusionnees.len() - 1].iter().cloned());
        // Les morceaux d'origine, dans l'ordre, avec leur nombre de mots dans la phrase soudée.
        let brutes = decoupe::phrases_coupees(&p, &analyses);
        let membres: Vec<(String, f64, usize)> = std::iter::once(&ph.cle).chain(&ph.fusionnees)
            .map(|c| brutes.iter().find(|b| &b.cle == c).map(|b| (c.clone(), b.t0, b.mots.len())).unwrap_or((c.clone(), ph.t0, 0)))
            .collect();
        // Le texte corrigé de la phrase soudée se répartit entre les morceaux : selon leurs propres corrections
        // d'avant la soudure si le compte de mots tombe juste, sinon au prorata de leurs mots d'origine.
        let corrige: Option<Vec<String>> = p.corrections.get(&ph.cle).map(|t| t.split_whitespace().map(String::from).collect());
        let comptes: Vec<usize> = match &corrige {
            None => membres.iter().map(|m| m.2).collect(),
            Some(mots) => {
                // Les morceaux suivants : leur correction gardée sous leur clé, ou leurs mots d'origine ; le premier
                // (dont la clé porte le texte soudé) prend le reste.
                let suivants: Vec<usize> = membres[1..].iter()
                    .map(|m| p.corrections.get(&m.0).map(|t| t.split_whitespace().count()).unwrap_or(m.2))
                    .collect();
                let reste = mots.len() as isize - suivants.iter().sum::<usize>() as isize;
                if reste > 0 { std::iter::once(reste as usize).chain(suivants).collect() } else { repartir(mots.len(), &membres.iter().map(|m| m.2).collect::<Vec<_>>()) }
            }
        };
        let mut debuts = Vec::with_capacity(comptes.len());
        let mut cumul = 0;
        for c in &comptes {
            debuts.push(cumul);
            cumul += c;
        }
        let t0_soudee = ph.t0;
        etat.modifier(&id, move |p| {
            p.fusions.retain(|c| !chaine.contains(c));
            for (k, (cle, _, _)) in membres.iter().enumerate() {
                match &corrige {
                    Some(mots) => {
                        let fin = (debuts[k] + comptes[k]).min(mots.len());
                        let morceau = mots[debuts[k].min(fin)..fin].join(" ");
                        if morceau.is_empty() { p.corrections.remove(cle); } else { p.corrections.insert(cle.clone(), morceau); }
                    }
                    None => { p.corrections.remove(cle); }
                }
            }
            // Chaque incrustation rejoint le morceau où elle tombe.
            for inc in p.incrustations.iter_mut().filter(|inc| inc.phrase == ph.cle) {
                let t = t0_soudee + inc.decalage;
                if let Some((cle, t0, _)) = membres.iter().rev().find(|m| m.1 <= t + 0.01).or(membres.first()) {
                    inc.phrase = cle.clone();
                    inc.decalage = (t - t0).max(0.0);
                }
            }
            if let Some(m) = p.montage.as_mut() {
                if let Some(d) = m.phrases.iter().find(|d| d.cle == ph.cle).cloned() {
                    // Mots retirés, forcés et en emphase : chacun revient au morceau qui le porte, renuméroté.
                    let part = |v: &Vec<usize>, k: usize| v.iter().filter(|&&i| i >= debuts[k] && i < debuts[k] + comptes[k]).map(|i| i - debuts[k]).collect::<Vec<_>>();
                    for (k, (cle, _, _)) in membres.iter().enumerate() {
                        m.phrases.retain(|x| &x.cle != cle);
                        m.phrases.push(Decision {
                            cle: cle.clone(),
                            masques: part(&d.masques, k),
                            forces: part(&d.forces, k),
                            emphase: d.emphase.as_ref().map(|e| part(e, k)),
                            transition: if k == 0 { d.transition.clone() } else { None },
                            transition_choisie: if k == 0 { d.transition_choisie.clone() } else { None },
                            ..d.clone()
                        });
                    }
                }
            }
        })
        .await?;
        return Ok(Json(json!({"fait": true})));
    }
    let (a, b) = match f.sens.as_str() {
        "suivante" if i + 1 < ps.len() => (ps[i].clone(), ps[i + 1].clone()),
        "precedente" if i > 0 => (ps[i - 1].clone(), ps[i].clone()),
        _ => return Err(refus("pas de phrase voisine de ce côté")),
    };
    if a.rush != b.rush {
        return Err(refus("les deux phrases viennent de rushs différents"));
    }
    // Les rangs des mots de B continuent ceux de A dans la phrase soudée.
    let na = a.mots.len();
    etat.modifier(&id, |p| {
        p.fusions.push(a.fusionnees.last().unwrap_or(&a.cle).clone());
        if p.corrections.contains_key(&a.cle) || p.corrections.contains_key(&b.cle) {
            // La correction de B reste aussi sous sa clé (ignorée tant que B est soudée) : la séparation la retrouve.
            p.corrections.insert(a.cle.clone(), format!("{} {}", a.texte, b.texte));
        }
        for inc in p.incrustations.iter_mut().filter(|inc| inc.phrase == b.cle) {
            inc.phrase = a.cle.clone();
            inc.decalage += b.t0 - a.t0;
        }
        if let Some(m) = p.montage.as_mut() {
            // La phrase soudée est gardée si l'une des deux l'était, avec les choix de celle-là ; les mots retirés,
            // forcés et en emphase des deux sont réunis.
            let da = m.phrases.iter().find(|d| d.cle == a.cle).cloned();
            let db = m.phrases.iter().find(|d| d.cle == b.cle).cloned();
            let base = match (&da, &db) {
                (Some(x), Some(y)) if !x.garder && y.garder => Some(y.clone()),
                (Some(x), _) => Some(x.clone()),
                (None, Some(y)) => Some(y.clone()),
                (None, None) => None,
            };
            if let Some(base) = base {
                let reunir = |va: Option<&Vec<usize>>, vb: Option<&Vec<usize>>| {
                    let mut v: Vec<usize> = va.cloned().unwrap_or_default();
                    v.extend(vb.into_iter().flatten().map(|i| i + na));
                    v.sort_unstable();
                    v.dedup();
                    v
                };
                let ea = da.as_ref().and_then(|d| d.emphase.as_ref());
                let eb = db.as_ref().and_then(|d| d.emphase.as_ref());
                let n = Decision {
                    cle: a.cle.clone(),
                    masques: reunir(da.as_ref().map(|d| &d.masques), db.as_ref().map(|d| &d.masques)),
                    forces: reunir(da.as_ref().map(|d| &d.forces), db.as_ref().map(|d| &d.forces)),
                    emphase: if ea.is_none() && eb.is_none() { None } else { Some(reunir(ea, eb)) },
                    transition: da.as_ref().map(|d| d.transition.clone()).unwrap_or(base.transition.clone()),
                    transition_choisie: da.as_ref().map(|d| d.transition_choisie.clone()).unwrap_or(base.transition_choisie.clone()),
                    ..base
                };
                m.phrases.retain(|x| x.cle != a.cle);
                m.phrases.push(n);
            }
            for c in m.accroche.iter_mut().filter(|c| **c == b.cle) {
                *c = a.cle.clone();
            }
            // Une même phrase ne joue qu'une fois dans l'accroche.
            let mut vues = std::collections::HashSet::new();
            m.accroche.retain(|c| vues.insert(c.clone()));
            let a_chapitre = m.chapitres.iter().any(|c| c.cle == a.cle);
            m.chapitres.retain(|c| c.cle != b.cle || !a_chapitre);
            for c in m.chapitres.iter_mut().filter(|c| c.cle == b.cle) {
                c.cle = a.cle.clone();
            }
        }
    })
    .await?;
    Ok(Json(json!({"fait": true})))
}

/// Répartit `total` mots entre des morceaux au prorata de leurs `poids` (au moins un mot par morceau quand c'est possible).
fn repartir(total: usize, poids: &[usize]) -> Vec<usize> {
    let somme: usize = poids.iter().sum::<usize>().max(1);
    let mut res: Vec<usize> = poids.iter().map(|w| total * w / somme).collect();
    let mut reste = total - res.iter().sum::<usize>();
    for r in res.iter_mut() {
        if reste == 0 { break; }
        if *r == 0 { *r = 1; reste -= 1; }
    }
    if let Some(dernier) = res.last_mut() { *dernier += reste; }
    res
}

#[derive(Deserialize)]
struct Coupure {
    cle: String,
    /// Début (temps du rush) du mot qui ouvre la seconde moitié.
    t: f64,
}

/// Coupe une phrase en deux avant un mot (la tête de lecture, ou le mot choisi). La seconde moitié garde les choix de
/// la phrase (rythme, cadre, mouvement), sans transition d'entrée ; ses mots retirés, forcés ou en emphase la suivent.
async fn couper_phrase(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(c): Json<Coupure>) -> Reponse {
    let p = etat.projet(&id).await?;
    let analyses = etat.analyses_du_projet(&p).await?;
    let ps = decoupe::phrases_projet(&p, &analyses);
    let ph = ps.iter().find(|x| x.cle == c.cle).cloned().ok_or_else(|| refus("phrase introuvable"))?;
    // L'interface reçoit les temps arrondis au centième.
    let k = ph.mots.iter().position(|m| m.t0 >= c.t - 0.006).filter(|&k| k > 0)
        .ok_or_else(|| refus("placez la coupe entre deux mots de la phrase, pas à son bord"))?;
    let tk = ph.mots[k].t0;
    // Morceaux d'origine qui composent la phrase affichée, et le mot d'origine le plus proche de la coupe (le texte
    // corrigé peut avoir un autre nombre de mots).
    let membres: Vec<&String> = std::iter::once(&ph.cle).chain(&ph.fusionnees).collect();
    let brutes = decoupe::phrases_coupees(&p, &analyses);
    let morceaux: Vec<&crate::modele::Phrase> = membres.iter().filter_map(|m| brutes.iter().find(|b| &&b.cle == m)).collect();
    let mut proche = (0usize, 0usize, f64::MAX);
    for (a, b) in morceaux.iter().enumerate() {
        for (j, m) in b.mots.iter().enumerate() {
            let e = (m.t0 - tk).abs();
            if e < proche.2 {
                proche = (a, j, e);
            }
        }
    }
    let (a, j, _) = proche;
    if morceaux.is_empty() || (a == 0 && j == 0) {
        return Err(refus("placez la coupe entre deux mots de la phrase, pas à son bord"));
    }
    let base = morceaux[a];
    let (origine, rang0) = decoupe::origine_morceau(&base.cle);
    let nouvelle = if j == 0 { base.cle.clone() } else { format!("{origine}+{}", rang0 + j) };
    let t_coupe = base.mots[j].t0;
    let precedent = if j == 0 { morceaux[a - 1].cle.clone() } else { String::new() };
    let base_cle = base.cle.clone();
    let reponse = nouvelle.clone();
    etat.modifier(&id, move |p| {
        if j == 0 {
            // La coupe tombe sur une soudure : on la défait.
            p.fusions.retain(|x| x != &precedent);
        } else {
            let ts = p.coupures.entry(origine.clone()).or_default();
            ts.push(t_coupe);
            ts.sort_by(|x, y| x.total_cmp(y));
            ts.dedup_by(|x, y| (*x - *y).abs() < 0.001);
            // Le morceau coupé était soudé à son suivant : c'est désormais sa seconde moitié qui l'est.
            for f in p.fusions.iter_mut().filter(|f| **f == base_cle) {
                *f = nouvelle.clone();
            }
        }
        if p.corrections.contains_key(&ph.cle) {
            let mots: Vec<&str> = ph.mots.iter().map(|m| m.mot.as_str()).collect();
            p.corrections.insert(ph.cle.clone(), mots[..k].join(" "));
            p.corrections.insert(nouvelle.clone(), mots[k..].join(" "));
        }
        for inc in p.incrustations.iter_mut().filter(|i| i.phrase == ph.cle && ph.t0 + i.decalage >= tk - 0.01) {
            inc.decalage = (ph.t0 + inc.decalage - tk).max(0.0);
            inc.phrase = nouvelle.clone();
        }
        if let Some(m) = p.montage.as_mut() {
            if let Some(d) = m.phrases.iter_mut().find(|d| d.cle == ph.cle) {
                let avant = |v: &Vec<usize>| v.iter().copied().filter(|&i| i < k).collect::<Vec<_>>();
                let apres = |v: &Vec<usize>| v.iter().filter(|&&i| i >= k).map(|i| i - k).collect::<Vec<_>>();
                let n = Decision {
                    cle: nouvelle.clone(),
                    transition: None,
                    transition_choisie: None,
                    masques: apres(&d.masques),
                    forces: apres(&d.forces),
                    emphase: d.emphase.as_ref().map(apres),
                    ..d.clone()
                };
                d.masques = avant(&d.masques);
                d.forces = avant(&d.forces);
                d.emphase = d.emphase.as_ref().map(avant);
                m.phrases.retain(|x| x.cle != n.cle);
                m.phrases.push(n);
            }
        }
    })
    .await?;
    Ok(Json(json!({"fait": true, "cle": reponse})))
}

async fn changer_phrase(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(c): Json<ChangementPhrase>) -> Reponse {
    let p = etat.projet(&id).await?;
    let ps = decoupe::phrases_projet(&p, &etat.analyses_du_projet(&p).await?);
    if !ps.iter().any(|ph| ph.cle == c.cle) {
        return Err(refus("phrase introuvable"));
    }
    let fait = etat.modifier(&id, |p| changer(p, &ps, &c)).await?;
    Ok(Json(json!({"fait": fait})))
}

#[derive(Deserialize, Default)]
struct NouvelleIncrustation {
    #[serde(default)]
    media: String,
    #[serde(default)]
    effet: String,
    #[serde(default)]
    texte: String,
    phrase: String,
    #[serde(default)]
    decalage: f64,
    duree: f64,
    #[serde(default)]
    position: String,
    taille: f64,
    #[serde(default)]
    fond_vert: bool,
    #[serde(default)]
    son: bool,
    #[serde(default)]
    couleur: String,
    #[serde(default)]
    fond: String,
    #[serde(default)]
    entree: String,
    #[serde(default)]
    x: Option<f64>,
    #[serde(default)]
    y: Option<f64>,
}

const ENTREES: &[&str] = &["", "aucune", "fondu", "splash", "zoom", "secousse", "glisse_gauche", "glisse_droite", "glisse_haut",
                            "glisse_bas", "machine"];
const POSITIONS: &[&str] = &["plein", "centre", "haut", "bas", "haut_gauche", "haut_droite", "bas_gauche", "bas_droite"];

/// Une incrustation commence au plus tard dix minutes après le début de sa phrase.
const DECALAGE_MAX: f64 = 600.0;

fn valider_incrustation(p: &Projet, n: NouvelleIncrustation) -> Result<Incrustation, String> {
    let texte: String = n.texte.trim().chars().take(300).collect();
    if texte.is_empty() && n.effet.is_empty() && !p.medias.iter().any(|m| m.id == n.media && m.genre != "son") {
        return Err("choisissez une image, un GIF ou une vidéo de la médiathèque, ou écrivez un texte".into());
    }
    if !["", "secousse", "noir_blanc"].contains(&n.effet.as_str()) {
        return Err("effet inconnu".into());
    }
    let est_texte = !texte.is_empty();
    Ok(Incrustation {
        id: nouvel_id(),
        media: if est_texte || !n.effet.is_empty() { String::new() } else { n.media },
        effet: if est_texte { String::new() } else { n.effet },
        phrase: n.phrase,
        decalage: if n.decalage.is_finite() { n.decalage.clamp(0.0, DECALAGE_MAX) } else { 0.0 },
        duree: n.duree.clamp(0.2, 30.0),
        position: if POSITIONS.contains(&n.position.as_str()) { n.position } else { "centre".into() },
        taille: n.taille.clamp(0.1, 1.0),
        fond_vert: n.fond_vert,
        son: n.son,
        texte,
        couleur: if ["blanc", "jaune", "noir"].contains(&n.couleur.as_str()) { n.couleur } else { "blanc".into() },
        fond: if ["aucun", "boite", "bandeau"].contains(&n.fond.as_str()) { n.fond } else { "aucun".into() },
        entree: if ENTREES.contains(&n.entree.as_str()) { n.entree } else { String::new() },
        x: n.x.map(|v| v.clamp(0.0, 1.0)),
        y: n.y.map(|v| v.clamp(0.0, 1.0)),
    })
}

/// Déplacer, raccourcir, réécrire une incrustation (calque d'aperçu, module Texte).
async fn modifier_incrustation(State(etat): State<EtatPartage>, Path((id, iid)): Path<(String, String)>,
                               Json(v): Json<Value>) -> Reponse {
    let medias: Vec<String> = etat.projet(&id).await?.medias.iter().filter(|m| m.genre != "son").map(|m| m.id.clone()).collect();
    let trouve = etat
        .modifier(&id, |p| {
            let Some(i) = p.incrustations.iter_mut().find(|i| i.id == iid) else { return false };
            if let (Some(x), Some(y)) = (v["x"].as_f64(), v["y"].as_f64()) {
                i.x = Some(x.clamp(0.0, 1.0));
                i.y = Some(y.clamp(0.0, 1.0));
            }
            if let Some(d) = v["duree"].as_f64() {
                i.duree = d.clamp(0.2, 30.0);
            }
            if let Some(d) = v["decalage"].as_f64().filter(|d| d.is_finite()) {
                i.decalage = d.clamp(0.0, DECALAGE_MAX);
            }
            if let Some(t) = v["taille"].as_f64() {
                i.taille = t.clamp(0.1, 1.0);
            }
            if let Some(e) = v["entree"].as_str().filter(|e| ENTREES.contains(e)) {
                i.entree = e.to_string();
            }
            if let Some(t) = v["texte"].as_str().filter(|t| !t.trim().is_empty() && !i.texte.is_empty()) {
                i.texte = t.trim().chars().take(300).collect();
            }
            if let Some(c) = v["couleur"].as_str().filter(|c| ["blanc", "jaune", "noir"].contains(c)) {
                i.couleur = c.to_string();
            }
            if let Some(f) = v["fond"].as_str().filter(|f| ["aucun", "boite", "bandeau"].contains(f)) {
                i.fond = f.to_string();
            }
            // Une place nommée remplace la position libre posée à la main sur la vidéo.
            if let Some(pos) = v["position"].as_str().filter(|s| POSITIONS.contains(s)) {
                i.position = pos.to_string();
                i.x = None;
                i.y = None;
            }
            if let Some(m) = v["media"].as_str().filter(|m| !i.media.is_empty() && medias.contains(&m.to_string())) {
                i.media = m.to_string();
            }
            if let Some(b) = v["fond_vert"].as_bool() {
                i.fond_vert = b;
            }
            if let Some(b) = v["son"].as_bool() {
                i.son = b;
            }
            true
        })
        .await?;
    if !trouve {
        return Err(refus("incrustation introuvable"));
    }
    Ok(Json(json!({})))
}

async fn ajouter_incrustation(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(n): Json<NouvelleIncrustation>)
                              -> Reponse {
    let p = etat.projet(&id).await?;
    if !decoupe::phrases_projet(&p, &etat.analyses_du_projet(&p).await?).iter().any(|ph| ph.cle == n.phrase) {
        return Err(refus("phrase introuvable"));
    }
    let inc = valider_incrustation(&p, n).map_err(refus)?;
    let iid = inc.id.clone();
    etat.modifier(&id, |p| p.incrustations.push(inc)).await?;
    Ok(Json(json!({"id": iid})))
}

async fn retirer_incrustation(State(etat): State<EtatPartage>, Path((id, iid)): Path<(String, String)>) -> Reponse {
    etat.modifier(&id, |p| p.incrustations.retain(|i| i.id != iid)).await?;
    Ok(Json(json!({})))
}

async fn monter(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    if p.rushs.is_empty() || p.rushs.iter().any(|r| r.etat != EtatRush::Pret) {
        return Err(refus("attendez que tous les rushs soient analysés"));
    }
    etat.file.ajouter(&etat, &id, Genre::Monter);
    Ok(Json(json!({})))
}

async fn apercu(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    if !p.rushs.iter().any(|r| r.etat == EtatRush::Pret) {
        return Err(refus("aucun rush analysé"));
    }
    etat.file.ajouter(&etat, &id, Genre::Apercu);
    Ok(Json(json!({})))
}

async fn rendu_final(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    if p.montage.is_none() {
        return Err(refus("proposez d'abord un montage"));
    }
    etat.file.ajouter(&etat, &id, Genre::Rendu);
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct Message {
    message: String,
}

/// Applique les actions décrites par le LLM (conversation ou commentaire) ; renvoie ce qui a été fait.
fn appliquer_actions(p: &mut Projet, ps: &[crate::modele::Phrase], v: &Value) -> Vec<String> {
    let cle_de = |n: &Value| n.as_u64().and_then(|n| ps.get(n as usize)).map(|ph| ph.cle.clone());
    let rang: HashMap<String, usize> = ps.iter().enumerate().map(|(i, ph)| (ph.cle.clone(), i)).collect();
    let mut actions = Vec::new();
    let mut reglages_llm = v["reglages"].as_object().cloned().unwrap_or_default();
    // Un son posé en incrustation devient la musique de fond : c'est ce que la personne voulait.
    for i in v["ajouter_incrustations"].as_array().into_iter().flatten() {
        let nom = i["media"].as_str().unwrap_or("");
        if p.medias.iter().any(|m| m.genre == "son" && (m.nom.eq_ignore_ascii_case(nom) || m.id == nom)) {
            reglages_llm.insert("musique".into(), json!(nom));
        }
    }
    let (faits, refus_) = appliquer_reglages(p, &reglages_llm);
    actions.extend(faits);
    actions.extend(refus_.into_iter().map(|r| format!("non appliqué : {r}")));
    for c in v["phrases"].as_array().into_iter().flatten() {
        let Some(cle) = cle_de(&c["id"]) else { continue };
        let changement = ChangementPhrase {
            cle: cle.clone(),
            garder: c["garder"].as_bool(),
            regime: c["regime"].as_str().map(String::from),
            cadre: c["cadre"].as_str().map(String::from),
            transition: None,
            mouvement: None,
            masques: None,
            emphase: None,
            emphase_auto: None,
            forces: None,
        };
        if let Some(f) = changer(p, ps, &changement) {
            actions.push(format!("Phrase {} : {f}", rang.get(&cle).copied().unwrap_or(0)));
        }
    }
    for i in v["ajouter_incrustations"].as_array().into_iter().flatten() {
        let texte = i["texte"].as_str().unwrap_or("").trim().to_string();
        // Un texte ne porte pas d'effet d'image ; une taille donnée en pourcentage revient entre 0 et 1.
        let effet = if texte.is_empty() { i["effet"].as_str().unwrap_or("").to_string() } else { String::new() };
        let taille = i["taille"].as_f64().map(|t| if t > 1.0 { t / 100.0 } else { t }).unwrap_or(0.4);
        let nom_media = i["media"].as_str().unwrap_or("").to_string();
        let trouve = p.medias.iter().find(|m| m.nom.eq_ignore_ascii_case(&nom_media) || m.id == nom_media);
        if texte.is_empty() && trouve.map(|m| m.genre == "son").unwrap_or(false) {
            continue;
        }
        let Some(phrase) = cle_de(&i["phrase"]) else { continue };
        let numero = rang.get(&phrase).copied().unwrap_or(0);
        let quoi = if !texte.is_empty() { format!("texte « {texte} »") } else if !effet.is_empty() { effet.clone() } else { format!("« {nom_media} »") };
        let n = NouvelleIncrustation {
            media: trouve.map(|m| m.id.clone()).unwrap_or_default(),
            effet,
            texte,
            phrase,
            decalage: i["decalage"].as_f64().unwrap_or(0.0),
            duree: i["duree"].as_f64().unwrap_or(2.0),
            position: i["position"].as_str().unwrap_or("centre").to_string(),
            taille,
            fond_vert: i["fond_vert"].as_bool().unwrap_or(false),
            son: i["son"].as_bool().unwrap_or(false),
            couleur: i["couleur"].as_str().unwrap_or("").to_string(),
            fond: i["fond"].as_str().unwrap_or("").to_string(),
            entree: i["entree"].as_str().unwrap_or("").to_string(),
            x: None,
            y: None,
        };
        match valider_incrustation(p, n) {
            Ok(inc) => {
                actions.push(format!("Incrustation {quoi} sur la phrase {numero}"));
                p.incrustations.push(inc);
            }
            Err(e) => actions.push(format!("non appliqué : {e}")),
        }
    }
    let a_retirer: Vec<String> = v["retirer_incrustations"].as_array().into_iter().flatten()
        .filter_map(|x| x.as_str().map(String::from)).collect();
    let avant = p.incrustations.len();
    p.incrustations.retain(|i| !a_retirer.contains(&i.id));
    if p.incrustations.len() < avant {
        actions.push(format!("{} incrustation(s) retirée(s)", avant - p.incrustations.len()));
    }
    actions
}

fn avec_echecs(texte: &str, actions: &[String]) -> String {
    let echecs: Vec<&str> = actions.iter().filter_map(|a| a.strip_prefix("non appliqué : ")).collect();
    if echecs.is_empty() {
        texte.to_string()
    } else {
        format!("{texte}\n\nAttention, je n'ai pas pu tout faire : {}.", echecs.join(" ; "))
    }
}

fn tous_prets(p: &Projet) -> bool {
    !p.rushs.is_empty() && p.rushs.iter().all(|r| r.etat == EtatRush::Pret)
}

async fn discuter(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(m): Json<Message>) -> Reponse {
    let message = m.message.trim().to_string();
    if message.is_empty() {
        return Err(refus("message vide"));
    }
    let texte_moi = message.clone();
    etat.modifier(&id, |p| p.discussion.push(Echange { role: "moi".into(), texte: texte_moi, quand: maintenant(), actions: vec![] }))
        .await?;
    let p = etat.projet(&id).await?;
    let analyses = etat.analyses_du_projet(&p).await.unwrap_or_default();
    let ps = decoupe::phrases_projet(&p, &analyses);
    let v = match llm::discuter(&etat, &p, &ps, &message).await {
        Ok(v) => v,
        Err(e) => {
            let texte = format!("Je n'ai pas pu répondre : {e:#}");
            etat.modifier(&id, |p| p.discussion.push(Echange { role: "edivid".into(), texte: texte.clone(), quand: maintenant(),
                                                                 actions: vec![] })).await?;
            return Err(refus(texte));
        }
    };
    let remonter = v["remonter"].as_bool().unwrap_or(false);
    let reponse_llm = v["reponse"].as_str().unwrap_or("C'est noté.").to_string();
    let (actions, reponse) = etat
        .modifier(&id, move |p| {
            let mut actions = appliquer_actions(p, &ps, &v);
            if remonter {
                actions.push("Nouveau montage complet par le LLM".into());
            }
            let reponse = avec_echecs(&reponse_llm, &actions);
            p.discussion.push(Echange { role: "edivid".into(), texte: reponse.clone(), quand: maintenant(), actions: actions.clone() });
            (actions, reponse)
        })
        .await?;
    // Règle de l'orchestrateur : tout changement appliqué donne un nouvel aperçu.
    if remonter && tous_prets(&p) {
        etat.file.ajouter(&etat, &id, Genre::Monter);
    } else if actions.iter().any(|a| !a.starts_with("non appliqué")) && tous_prets(&p) {
        etat.file.ajouter(&etat, &id, Genre::Apercu);
    }
    Ok(Json(json!({"reponse": reponse, "actions": actions})))
}

// ---------------------------------------------------------------- commentaire sur un instant

#[derive(Deserialize)]
struct Commentaire {
    /// Instant commenté : dans la vidéo montée (apercu, rendu) ou dans un rush (origine).
    t: f64,
    vue: String,
    #[serde(default)]
    rush: String,
    texte: String,
    /// Proposition précédente, quand la personne corrige.
    #[serde(default)]
    precedente: Option<String>,
}

fn minutes(t: f64) -> String {
    let s = t.max(0.0).round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

async fn commenter(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(c): Json<Commentaire>) -> Reponse {
    let texte = c.texte.trim().to_string();
    if texte.is_empty() {
        return Err(refus("décrivez la correction voulue"));
    }
    let p = etat.projet(&id).await?;
    let analyses = etat.analyses_du_projet(&p).await?;
    let ps = decoupe::phrases_projet(&p, &analyses);
    if ps.is_empty() {
        return Err(refus("pas encore de transcription"));
    }
    // Quelle phrase passe à cet instant ?
    let (rush, src) = if c.vue == "origine" {
        (c.rush.clone(), c.t)
    } else {
        let sortie = if c.vue == "rendu" { p.rendu.as_ref() } else { p.apercu.as_ref() };
        let plans = sortie.and_then(|s| s.rapport["plans_detail"].as_array().cloned()).unwrap_or_default();
        let plan = plans.iter().find(|pl| {
            let (t0, d) = (pl["t"].as_f64().unwrap_or(0.0), pl["d"].as_f64().unwrap_or(0.0));
            c.t >= t0 && c.t < t0 + d
        });
        match plan {
            Some(pl) => (pl["rush"].as_str().unwrap_or("").to_string(),
                         pl["src"].as_f64().unwrap_or(0.0) + c.t - pl["t"].as_f64().unwrap_or(0.0)),
            None => return Err(refus("cet aperçu est ancien : mettez-le à jour avant de commenter")),
        }
    };
    let numero = ps
        .iter()
        .enumerate()
        .filter(|(_, ph)| ph.rush == rush)
        .min_by(|(_, a), (_, b)| {
            let da = if src < a.t0 { a.t0 - src } else if src > a.t1 { src - a.t1 } else { 0.0 };
            let db = if src < b.t0 { b.t0 - src } else if src > b.t1 { src - b.t1 } else { 0.0 };
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(i, _)| i)
        .ok_or_else(|| anyhow!("instant hors des rushs"))?;
    let precedente = c.precedente.as_ref().and_then(|pid| etat.propositions.lock().unwrap().get(pid).cloned());
    let v = llm::commenter(&etat, &p, &ps, numero, &minutes(c.t), &texte, precedente.as_ref()).await?;
    // Essai à blanc sur une copie : ce que la proposition changerait, et sur quelle plage.
    let mut copie = p.clone();
    let actions = appliquer_actions(&mut copie, &ps, &v);
    let de = v["de"].as_u64().map(|n| n as usize).unwrap_or(numero).min(ps.len() - 1);
    let a = v["a"].as_u64().map(|n| n as usize).unwrap_or(numero).clamp(de, ps.len() - 1);
    let cles: Vec<&str> = ps[de..=a].iter().map(|ph| ph.cle.as_str()).collect();
    let prog = decoupe::programme(&copie, &analyses, &ps, true);
    let plans: Vec<&decoupe::Plan> = prog.plans.iter().filter(|pl| !pl.accroche && cles.contains(&pl.phrase.as_str())).collect();
    let plage_sortie = (!plans.is_empty()).then(|| {
        json!([plans.first().unwrap().sortie_t0, plans.last().map(|pl| pl.sortie_t0 + pl.duree).unwrap_or(0.0)])
    });
    let pid = nouvel_id();
    let proposition = json!({
        "id": pid,
        "t": c.t, "vue": c.vue, "texte": texte,
        "phrase": numero, "de": de, "a": a,
        "plage_source": {"rush": ps[de].rush, "debut": ps[de].t0, "fin": ps[a].t1},
        "plage_sortie": plage_sortie,
        "reformulation": v["reformulation"], "explication": v["explication"],
        "possible": v["possible"].as_bool().unwrap_or(true),
        "actions": actions,
        "brut": v,
    });
    etat.propositions.lock().unwrap().insert(pid.clone(), proposition.clone());
    Ok(Json(proposition))
}

async fn valider_commentaire(State(etat): State<EtatPartage>, Path((id, pid)): Path<(String, String)>) -> Reponse {
    let proposition = etat.propositions.lock().unwrap().remove(&pid).ok_or_else(|| anyhow!("proposition expirée"))?;
    let p = etat.projet(&id).await?;
    let ps = decoupe::phrases_projet(&p, &etat.analyses_du_projet(&p).await?);
    let v = proposition["brut"].clone();
    let moi = format!("Commentaire à {} : {}", minutes(proposition["t"].as_f64().unwrap_or(0.0)),
                      proposition["texte"].as_str().unwrap_or(""));
    let reformulation = proposition["reformulation"].as_str().unwrap_or("").to_string();
    let actions = etat
        .modifier(&id, move |p| {
            let actions = appliquer_actions(p, &ps, &v);
            p.discussion.push(Echange { role: "moi".into(), texte: moi, quand: maintenant(), actions: vec![] });
            p.discussion.push(Echange { role: "edivid".into(), texte: avec_echecs(&format!("{reformulation} C'est appliqué."), &actions),
                                        quand: maintenant(), actions: actions.clone() });
            actions
        })
        .await?;
    if actions.iter().any(|a| !a.starts_with("non appliqué")) && tous_prets(&p) {
        etat.file.ajouter(&etat, &id, Genre::Apercu);
    }
    Ok(Json(json!({"actions": actions})))
}

async fn annuler_commentaire(State(etat): State<EtatPartage>, Path((_id, pid)): Path<(String, String)>) -> Reponse {
    etat.propositions.lock().unwrap().remove(&pid);
    Ok(Json(json!({})))
}

// ---------------------------------------------------------------- script courant, vidéo d'origine

async fn programme(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    let analyses = etat.analyses_du_projet(&p).await?;
    let ps = decoupe::phrases_projet(&p, &analyses);
    let prog = decoupe::programme(&p, &analyses, &ps, true);
    let mut v = decoupe::programme_json(&prog);
    v["rushs"] = json!(analyses.iter().map(|(rid, a)| json!({"id": rid, "duree": a.duree})).collect::<Vec<_>>());
    // Les sous-titres tels que le rendu les écrira, groupe par groupe : l'aperçu en direct les dessine.
    v["sous_titres_groupes"] = json!(rendu::groupes_sous_titres(&prog, &p.reglages).iter()
        .map(|g| json!([(g.debut * 1000.0).round() / 1000.0, (g.fin * 1000.0).round() / 1000.0, g.mots]))
        .collect::<Vec<_>>());
    Ok(Json(v))
}

async fn video_origine(State(etat): State<EtatPartage>, Path((id, rid)): Path<(String, String)>, requete: Request)
                       -> Result<Response, Erreur> {
    // Le projet et son rush doivent exister : l'adresse ne désigne jamais un autre dossier.
    let p = etat.projet(&id).await?;
    if !p.rushs.iter().any(|r| r.id == rid) {
        return Err(Erreur(StatusCode::NOT_FOUND, "rush introuvable".into()));
    }
    let chemin = etat.dossier_travail(&id, &rid).join("proxy.mp4");
    if !chemin.exists() {
        return Err(Erreur(StatusCode::NOT_FOUND, "version d'origine en préparation".into()));
    }
    Ok(ServeFile::new(chemin).try_call(requete).await.map_err(|e| anyhow!("{e}"))?.into_response())
}

async fn fichier_sortie(State(etat): State<EtatPartage>, Path((id, nom)): Path<(String, String)>, requete: Request)
                        -> Result<Response, Erreur> {
    if nom.contains('/') || nom.contains('\\') || nom.starts_with('.') {
        return Err(refus("nom invalide"));
    }
    etat.projet(&id).await?;
    let chemin = etat.dossier_projet(&id).join("sorties").join(&nom);
    if !chemin.exists() {
        return Err(Erreur(StatusCode::NOT_FOUND, "fichier introuvable".into()));
    }
    Ok(ServeFile::new(chemin).try_call(requete).await.map_err(|e| anyhow!("{e}"))?.into_response())
}

async fn evenements(State(etat): State<EtatPartage>, Path(id): Path<String>)
                    -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let flux = BroadcastStream::new(etat.evenements.subscribe()).filter_map(move |e| {
        let id = id.clone();
        async move {
            let e = e.ok()?;
            (e.projet == id || e.genre == "file").then(|| Ok(Event::default().event(e.genre.clone()).data(
                json!({"projet": e.projet, "donnees": e.donnees}).to_string())))
        }
    });
    Sse::new(flux).keep_alive(KeepAlive::default())
}

// ---------------------------------------------------------------- consignes, coulisses, Drive du projet

#[derive(Deserialize)]
struct Texte {
    texte: String,
}

async fn changer_consignes(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(t): Json<Texte>) -> Reponse {
    let texte: String = t.texte.trim().chars().take(4000).collect();
    etat.modifier(&id, |p| p.consignes = texte).await?;
    Ok(Json(json!({})))
}

/// Les consignes réellement envoyées au LLM, pour les lire et s'en inspirer.
async fn coulisses(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    Ok(Json(json!({
        "monteur": llm::consigne_monteur(&p, p.rushs.len() > 1),
        "critique": llm::CONSIGNE_CRITIQUE,
        "assistant": llm::CONSIGNE_DISCUSSION,
    })))
}

async fn envoyer_drive(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    if p.rendu.is_none() {
        return Err(refus("fabriquez d'abord la vidéo finale"));
    }
    let e = etat.clone();
    tokio::spawn(async move {
        match drive::deposer(&e, &id).await {
            Ok(chemin) => e.emettre(&id, "drive", json!({"chemin": chemin})),
            Err(err) => e.emettre(&id, "erreur", json!({"travail": "Envoi sur le Drive", "message": format!("{err:#}")})),
        }
    });
    Ok(Json(json!({})))
}

// ---------------------------------------------------------------- paramètres

async fn voir_parametres(State(etat): State<EtatPartage>) -> Json<Value> {
    let p = etat.parametres.read().await.clone();
    let mut v = parametres::vue(&p);
    v["etat_drive"] = drive::vue(&etat);
    if let Some(comptes) = v["comptes"].as_array_mut() {
        for c in comptes.iter_mut() {
            let email = c["email"].as_str().unwrap_or("").to_string();
            c["youtube"] = json!(youtube::autorise(&etat, &email));
        }
    }
    v["nvenc"] = json!(etat.nvenc);
    Json(v)
}

async fn changer_parametres(State(etat): State<EtatPartage>, Json(recu): Json<Value>) -> Reponse {
    let nouveau = {
        let actuels = etat.parametres.read().await.clone();
        parametres::fusionner(&actuels, &recu)?
    };
    parametres::enregistrer(&etat.cfg.donnees, &nouveau)?;
    *etat.parametres.write().await = nouveau.clone();
    etat.drive.reveil.notify_one();
    Ok(Json(parametres::vue(&nouveau)))
}

async fn essai_courriel(State(etat): State<EtatPartage>) -> Reponse {
    let p = etat.parametres.read().await.clone();
    courriel::envoyer(&p.courriel, "EDIVID — courriel d'essai",
                      &format!("Bonjour,\n\nCe courriel confirme qu'EDIVID sait vous prévenir. Vous recevrez un message \
                                quand un montage ou une vidéo finale sera prête.\n\n{}\n\n— EDIVID", p.url_publique))
        .await?;
    Ok(Json(json!({"message": format!("Courriel envoyé à {}", p.courriel.destinataires.join(", "))})))
}

async fn verifier_drive(State(etat): State<EtatPartage>) -> Reponse {
    let p = etat.parametres.read().await.clone();
    // Le Drive de chaque compte relié, et le Drive réglé à la main (rclone config) s'il sert encore.
    let mut drives: Vec<(String, parametres::Drive)> = p
        .comptes
        .iter()
        .filter(|c| !c.distant.is_empty())
        .map(|c| (c.email.clone(), parametres::Drive { distant: c.distant.clone(), ..p.drive.clone() }))
        .collect();
    if p.drive.actif && !drives.iter().any(|(_, d)| d.distant == p.drive.distant) {
        drives.push((p.drive.distant.clone(), p.drive.clone()));
    }
    if drives.is_empty() {
        return Err(refus("aucun Drive relié : reliez d'abord un compte Google (carte « Connexion avec Google »)"));
    }
    let mut lignes = Vec::new();
    let mut echec = false;
    for (qui, d) in drives {
        match drive::verifier(&d).await {
            Ok(m) => lignes.push(format!("{qui} : {m}")),
            Err(e) => {
                echec = true;
                lignes.push(format!("{qui} : {e:#}"));
            }
        }
    }
    if echec {
        return Err(refus(lignes.join(" — ")));
    }
    Ok(Json(json!({"message": lignes.join(" — ")})))
}

async fn passage_drive(State(etat): State<EtatPartage>) -> Reponse {
    let p = etat.parametres.read().await.clone();
    if !p.drive.actif && !p.comptes.iter().any(|c| c.veille) {
        return Err(refus("activez d'abord la veille d'un Drive"));
    }
    etat.drive.reveil.notify_one();
    Ok(Json(json!({})))
}

// ---------------------------------------------------------------- habillage et générique

const POSITIONS_HABILLAGE: &[&str] = &["haut_gauche", "haut_droite", "bas_gauche", "bas_droite", "haut", "bas"];

/// Remplace l'habillage du projet (liste entière), après vérification de chaque élément.
async fn changer_habillage(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(v): Json<Vec<Habillage>>) -> Reponse {
    let p = etat.projet(&id).await?;
    if v.len() > 6 {
        return Err(refus("six éléments d'habillage au plus"));
    }
    let mut propre = Vec::new();
    for mut h in v {
        match h.genre.as_str() {
            "logo" => {
                if !p.medias.iter().any(|m| m.id == h.media && (m.genre == "image" || m.genre == "gif")) {
                    return Err(refus("le logo doit être une image de la médiathèque du projet"));
                }
                h.texte.clear();
            }
            "texte" => {
                h.texte = h.texte.trim().chars().take(80).collect();
                if h.texte.is_empty() {
                    return Err(refus("le texte d'habillage est vide"));
                }
                h.media.clear();
                if !["blanc", "noir", "jaune"].contains(&h.couleur.as_str()) {
                    h.couleur = "blanc".into();
                }
            }
            _ => return Err(refus("un élément d'habillage est un logo ou un texte")),
        }
        if !POSITIONS_HABILLAGE.contains(&h.position.as_str()) {
            h.position = "haut_droite".into();
        }
        h.taille = if h.taille > 0.0 { h.taille.clamp(0.03, 0.6) } else if h.genre == "logo" { 0.18 } else { 0.04 };
        h.opacite = if h.opacite > 0.0 { h.opacite.clamp(0.1, 1.0) } else { 0.9 };
        h.ombre = h.ombre.clamp(0.0, 1.0);
        h.halo = h.halo.clamp(0.0, 1.0);
        if h.halo_couleur != "noir" {
            h.halo_couleur = "blanc".into();
        }
        if h.id.is_empty() {
            h.id = nouvel_id();
        }
        propre.push(h);
    }
    etat.modifier(&id, |p| p.habillage = propre.clone()).await?;
    Ok(Json(json!({"habillage": propre})))
}

/// Vérifie une séquence du générique : une vidéo de la médiathèque, un carton (titre, image facultative), ou une
/// intro (`rayon` « intros ») ou une fin (« fins ») de la bibliothèque `donnees` (celle du propriétaire du projet),
/// avec un jingle facultatif.
fn borner_sequence(donnees: &std::path::Path, rayon: &str, p: &Projet, s: Option<Sequence>) -> Result<Option<Sequence>, String> {
    let Some(mut s) = s else { return Ok(None) };
    s.titre = s.titre.trim().chars().take(80).collect();
    s.sous_titre = s.sous_titre.trim().chars().take(120).collect();
    if s.genre != "bibliotheque" {
        s.element.clear();
        s.jingle.clear();
    }
    match s.genre.as_str() {
        "bibliotheque" => {
            let f = crate::rayons::fiche(donnees, rayon, &s.element).ok_or("choisissez un élément de la bibliothèque")?;
            if !s.jingle.is_empty() && crate::rayons::fiche(donnees, "jingles", &s.jingle).is_none() {
                return Err("ce jingle n'est plus dans la bibliothèque".into());
            }
            s.media.clear();
            s.duree = f["duree"].as_f64().unwrap_or(3.0).clamp(1.0, 60.0);
        }
        "video" => {
            if !p.medias.iter().any(|m| m.id == s.media && m.genre == "video") {
                return Err("choisissez une vidéo de la médiathèque du projet".into());
            }
            s.duree = s.duree.clamp(0.0, 60.0);
        }
        "carton" => {
            if !s.media.is_empty() && !p.medias.iter().any(|m| m.id == s.media && (m.genre == "image" || m.genre == "gif")) {
                return Err("l'image du carton doit être une image de la médiathèque".into());
            }
            if s.titre.is_empty() && s.media.is_empty() {
                return Err("un carton a besoin d'un titre ou d'une image".into());
            }
            s.duree = if s.duree > 0.0 { s.duree.clamp(1.5, 10.0) } else { 3.0 };
        }
        _ => return Err("une séquence du générique est une vidéo, un carton ou un élément de la bibliothèque".into()),
    }
    Ok(Some(s))
}

async fn changer_generique(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(g): Json<Generique>) -> Reponse {
    let p = etat.projet(&id).await?;
    let d = crate::rayons::racine(&etat.cfg.donnees, &p.proprietaire);
    let g = Generique { debut: borner_sequence(&d, "intros", &p, g.debut).map_err(refus)?,
                        fin: borner_sequence(&d, "fins", &p, g.fin).map_err(refus)? };
    etat.modifier(&id, |p| p.generique = g.clone()).await?;
    Ok(Json(json!({"generique": g})))
}

/// Titre, description, mots-clés, texte et choix de la vignette.
async fn changer_fiche(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(mut f): Json<crate::modele::Fiche>) -> Reponse {
    f.titre = f.titre.trim().chars().take(100).collect();
    f.description = f.description.trim().chars().take(5000).collect();
    f.mots_cles = f.mots_cles.iter().map(|m| m.trim().chars().take(60).collect::<String>()).filter(|m| !m.is_empty()).take(30).collect();
    f.texte_vignette = f.texte_vignette.trim().chars().take(80).collect();
    if !f.vignette.is_empty() && !crate::vignette::existe(&crate::vignette::dossier(&etat, &id), &f.vignette) {
        return Err(refus("vignette introuvable"));
    }
    etat.modifier(&id, |p| p.fiche = f.clone()).await?;
    Ok(Json(json!({"fiche": f})))
}

async fn voir_vignettes(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    etat.projet(&id).await?;
    let en_cours = etat.file.visibles().iter().any(|t| t.projet == id && t.libelle.starts_with("Vignettes"));
    Ok(Json(json!({"vignettes": crate::vignette::liste(&etat, &id), "en_cours": en_cours})))
}

/// Quatre nouvelles propositions (carte graphique, en file).
async fn fabriquer_vignettes(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(d): Json<crate::vignette::Demande>) -> Reponse {
    let p = etat.projet(&id).await?;
    crate::vignette::verifier(&crate::rayons::racine(&etat.cfg.donnees, &p.proprietaire), &d).map_err(|e| refus(e.to_string()))?;
    etat.file.ajouter(&etat, &id, Genre::Vignettes(serde_json::to_string(&d).map_err(|e| anyhow!("{e}"))?));
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct Titrer {
    #[serde(default)]
    logo: bool,
}

/// Repose le texte de la fiche sur les vignettes déjà dessinées (processeur, quelques secondes).
async fn titrer_vignettes(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(t): Json<Titrer>) -> Reponse {
    crate::vignette::retitrer(&etat, &id, t.logo).await?;
    Ok(Json(json!({"vignettes": crate::vignette::liste(&etat, &id)})))
}

async fn fichier_vignette(State(etat): State<EtatPartage>, Path((id, nom)): Path<(String, String)>, requete: Request)
                          -> Result<Response, Erreur> {
    etat.projet(&id).await?;
    let f = crate::vignette::chemin(&etat, &id, &nom).map_err(|e| Erreur(StatusCode::NOT_FOUND, e.to_string()))?;
    Ok(ServeFile::new(f).try_call(requete).await.map_err(|e| anyhow!("{e}"))?.into_response())
}

/// La bibliothèque d'habillage du propriétaire du projet (intros, fins, jingles, styles, photos).
async fn voir_rayons(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    Ok(Json(crate::rayons::catalogue(&etat.cfg.donnees, &p.proprietaire)))
}

// ---------------------------------------------------------------- Google Drive : choisir des fichiers

#[derive(Deserialize)]
struct Parcours {
    #[serde(default)]
    compte: String,
    #[serde(default)]
    chemin: String,
    #[serde(default)]
    genre: String,
}

/// Le Drive relié d'un compte (le premier s'il n'est pas précisé).
async fn drive_du_compte(etat: &EtatPartage, compte: &str) -> Result<(String, String), Erreur> {
    let p = etat.parametres.read().await;
    p.comptes
        .iter()
        .filter(|c| !c.distant.is_empty())
        .find(|c| compte.is_empty() || c.email.eq_ignore_ascii_case(compte))
        .map(|c| (c.email.clone(), c.distant.clone()))
        .ok_or_else(|| refus("aucun Google Drive relié : connectez votre compte Google dans Paramètres"))
}

async fn parcourir_drive(State(etat): State<EtatPartage>, Query(q): Query<Parcours>) -> Reponse {
    let (email, distant) = drive_du_compte(&etat, &q.compte).await?;
    let comptes: Vec<Value> = etat.parametres.read().await.comptes.iter().filter(|c| !c.distant.is_empty())
        .map(|c| json!({"email": c.email, "nom": c.nom})).collect();
    let mut v = drive::parcourir(&distant, q.chemin.trim_matches('/'), &q.genre).await?;
    v["compte"] = json!(email);
    v["comptes"] = json!(comptes);
    Ok(Json(v))
}

#[derive(Deserialize)]
struct FichierDrive {
    chemin: String,
    nom: String,
    #[serde(default)]
    taille: u64,
}

#[derive(Deserialize)]
struct ImportDrive {
    #[serde(default)]
    compte: String,
    fichiers: Vec<FichierDrive>,
    /// « rushs » ou « medias ».
    cible: String,
}

/// Télécharge des fichiers du Drive dans le projet : les rushs apparaissent aussitôt (« Téléchargement »),
/// puis suivent le même chemin qu'un fichier déposé.
async fn importer_drive(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(i): Json<ImportDrive>) -> Reponse {
    etat.projet(&id).await?;
    let (_, distant) = drive_du_compte(&etat, &i.compte).await?;
    if i.fichiers.is_empty() {
        return Err(refus("choisissez au moins un fichier"));
    }
    let rushs = i.cible == "rushs";
    let dossier = etat.dossier_projet(&id).join(if rushs { "rushs" } else { "medias" });
    tokio::fs::create_dir_all(&dossier).await.map_err(anyhow::Error::from)?;
    let mut a_faire = Vec::new();
    for f in &i.fichiers {
        let fid = nouvel_id();
        let fichier = format!("{fid}.{}", extension(&f.nom));
        a_faire.push((fid, fichier, f.chemin.clone(), f.nom.chars().take(120).collect::<String>(), f.taille));
    }
    if rushs {
        let nouveaux: Vec<Rush> = a_faire.iter().map(|(fid, fichier, _, nom, taille)| Rush {
            id: fid.clone(), nom: nom.clone(), fichier: fichier.clone(), taille: *taille, etat: EtatRush::Telechargement,
            erreur: None, source: None, fiche: Default::default() }).collect();
        etat.modifier(&id, |p| p.rushs.extend(nouveaux)).await?;
    }
    let n = a_faire.len();
    let etat2 = etat.clone();
    tokio::spawn(async move {
        for (k, (fid, fichier, chemin, nom, taille)) in a_faire.into_iter().enumerate() {
            let local = dossier.join(&fichier);
            let libelle = format!("Téléchargement depuis Google Drive ({}/{n}) : {nom}", k + 1);
            let res = drive::telecharger(&etat2, &id, &distant, &chemin, &local, taille, &libelle).await;
            if rushs {
                let echec = res.as_ref().err().map(|e| format!("téléchargement depuis Google Drive impossible : {e:#}"));
                let _ = etat2.modifier(&id, |p| {
                    if let Some(r) = p.rushs.iter_mut().find(|r| r.id == fid) {
                        r.etat = if echec.is_some() { EtatRush::Erreur } else { EtatRush::Televerse };
                        r.erreur = echec.clone();
                        if let Ok(t) = std::fs::metadata(&local).map(|m| m.len()) {
                            r.taille = t;
                        }
                    }
                }).await;
                if res.is_ok() {
                    etat2.file.ajouter(&etat2, &id, Genre::Preparer(fid));
                }
            } else {
                let media = match res {
                    Ok(()) => rendu::sonder_media(&local, &nom).await.map(|(genre, duree, a_son)| Media {
                        id: fid, nom: nom.clone(), fichier: fichier.clone(), genre, duree, a_son }),
                    Err(e) => Err(e),
                };
                match media {
                    Ok(m) => { let _ = etat2.modifier(&id, |p| p.medias.push(m)).await; }
                    Err(e) => {
                        let _ = tokio::fs::remove_file(&local).await;
                        etat2.emettre(&id, "erreur", json!({"travail": "Import depuis Google Drive", "message": format!("{nom} : {e:#}")}));
                    }
                }
            }
        }
        etat2.signaler(&id, "Téléchargement depuis Google Drive", 100.0);
    });
    Ok(Json(json!({"lances": n})))
}

// ---------------------------------------------------------------- jeux de réglages

async fn voir_jeux(State(etat): State<EtatPartage>) -> Json<Value> {
    Json(json!({"jeux": jeux::liste(&etat.cfg.donnees)}))
}

#[derive(Deserialize)]
struct NouveauJeu {
    nom: String,
    projet: String,
}

/// Enregistre les réglages et la PostProd du projet sous ce nom.
async fn ajouter_jeu(State(etat): State<EtatPartage>, Json(j): Json<NouveauJeu>) -> Reponse {
    let p = etat.projet(&j.projet).await?;
    let medias = etat.dossier_projet(&p.id).join("medias");
    Ok(Json(json!(jeux::ajouter(&etat.cfg.donnees, &j.nom, &p, &medias).await?)))
}

async fn retirer_jeu(State(etat): State<EtatPartage>, Path(jid): Path<String>) -> Reponse {
    jeux::retirer(&etat.cfg.donnees, &jid)?;
    Ok(Json(json!({})))
}

/// Recharge un jeu sur le projet : chaque réglage passe par la même validation qu'à la main.
async fn appliquer_jeu(State(etat): State<EtatPartage>, Path((id, jid)): Path<(String, String)>) -> Reponse {
    let jeu = jeux::trouver(&etat.cfg.donnees, &jid).ok_or_else(|| refus("ce jeu de réglages n'existe plus"))?;
    // Le projet d'abord : sinon la copie des médias créerait le dossier d'un projet qui n'existe pas.
    etat.projet(&id).await?;
    // Logos et vidéos du jeu : copiés dans la médiathèque du projet avant d'y faire référence.
    jeux::copier_medias(&jeu.medias, &jeux::dossier(&etat.cfg.donnees, &jid), &etat.dossier_projet(&id).join("medias")).await?;
    let changements: serde_json::Map<String, Value> = jeu.reglages.clone().into_iter().collect();
    let (faits, refus_) = etat
        .modifier(&id, |p| {
            // La musique d'un autre projet n'est pas dans cette médiathèque : on garde celle du projet.
            let mut changements = changements.clone();
            if let Some(m) = changements.get("musique").and_then(Value::as_str) {
                if !m.is_empty() && !p.medias.iter().any(|x| x.id == m) {
                    changements.remove("musique");
                }
            }
            let res = appliquer_reglages(p, &changements);
            p.postprod = jeu.postprod.clone();
            for m in &jeu.medias {
                if !p.medias.iter().any(|x| x.id == m.id) {
                    p.medias.push(m.clone());
                }
            }
            p.habillage = jeu.habillage.clone();
            p.generique = jeu.generique.clone();
            res
        })
        .await?;
    Ok(Json(json!({"faits": faits, "refus": refus_, "jeu": jeu.nom})))
}

// ---------------------------------------------------------------- bibliothèque

async fn voir_bibliotheque(State(etat): State<EtatPartage>) -> Json<Value> {
    Json(json!({"integree": bibliotheque::integree(), "perso": bibliotheque::perso(&etat.cfg.donnees)}))
}

#[derive(Deserialize)]
struct NouvelleDemande {
    titre: String,
    texte: String,
}

async fn ajouter_demande(State(etat): State<EtatPartage>, Json(d): Json<NouvelleDemande>) -> Reponse {
    if d.texte.trim().is_empty() {
        return Err(refus("la demande est vide"));
    }
    let titre = if d.titre.trim().is_empty() { d.texte.chars().take(40).collect::<String>() } else { d.titre };
    Ok(Json(json!(bibliotheque::ajouter(&etat.cfg.donnees, &titre, &d.texte)?)))
}

async fn retirer_demande(State(etat): State<EtatPartage>, Path(did): Path<String>) -> Reponse {
    bibliotheque::retirer(&etat.cfg.donnees, &did)?;
    Ok(Json(json!({})))
}

// ---------------------------------------------------------------- comptes Google

#[derive(Deserialize)]
struct ChangementCompte {
    email: String,
    veille: bool,
}

async fn changer_compte(State(etat): State<EtatPartage>, Json(c): Json<ChangementCompte>) -> Reponse {
    let mut p = etat.parametres.write().await;
    let compte = p.comptes.iter_mut().find(|x| x.email.eq_ignore_ascii_case(&c.email)).ok_or_else(|| anyhow!("compte inconnu"))?;
    if c.veille && compte.distant.is_empty() {
        return Err(refus("le Drive de ce compte n'est pas relié : reconnectez-le avec Google"));
    }
    compte.veille = c.veille;
    parametres::enregistrer(&etat.cfg.donnees, &p)?;
    drop(p);
    etat.drive.reveil.notify_one();
    Ok(Json(json!({})))
}

async fn retirer_compte(State(etat): State<EtatPartage>, Path(email): Path<String>) -> Reponse {
    let distant = {
        let mut p = etat.parametres.write().await;
        let distant = p.comptes.iter().find(|c| c.email.eq_ignore_ascii_case(&email)).map(|c| c.distant.clone());
        p.comptes.retain(|c| !c.email.eq_ignore_ascii_case(&email));
        parametres::enregistrer(&etat.cfg.donnees, &p)?;
        distant
    };
    // Les jetons du Drive et de YouTube sont oubliés aussi.
    youtube::oublier(&etat, &email);
    if let Some(d) = distant.filter(|d| !d.is_empty()) {
        let _ = tokio::process::Command::new(drive::rclone()).args(["config", "delete", d.trim_end_matches(':')]).output().await;
    }
    Ok(Json(json!({})))
}

// ---------------------------------------------------------------- PostProd

/// Ce que le navigateur joue en direct sur l'aperçu : les filtres ffmpeg de la partie directe de la chaîne de la
/// voix, le lieu, les pistes à part de l'aperçu, et le gain final s'il est déjà mesuré pour ces réglages.
async fn son_direct(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    let espace = reglages::texte(&p.reglages, "espace");
    let lieu = rendu::lieu_direct(&etat, &espace).await?.map(|(_, part)| json!({"url": format!("/api/son/lieu/{espace}"), "part": part}));
    Ok(Json(json!({
        "filtres": rendu::filtres_direct(&p.reglages, &rendu::filtres_timbre(&etat, &id, &p.reglages).await),
        "lieu": lieu,
        "timbre": {"reference": reglages::texte(&p.reglages, "reference_timbre"), "prete": rendu::reference_prete(&etat, &p)},
        "pistes": p.apercu.as_ref().map(|a| a.rapport["son_direct"].clone()),
    })))
}

/// Référence « cette voix, sans la pièce » : calculée sur la carte graphique (séchage, reconstruction d'une minute,
/// spectre), environ une minute.
async fn son_reference(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    if etat.file.occupe(&id) {
        return Err(refus("un travail est en cours sur ce projet : attendez sa fin"));
    }
    rendu::calculer_reference_cette_voix(&etat, &id).await?;
    Ok(Json(json!({"prete": true})))
}

/// Gain final du son en direct pour les réglages actuels (quelques secondes la première fois, puis gardé).
async fn son_niveau(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    let p = etat.projet(&id).await?;
    Ok(Json(json!({"gain": rendu::niveau_direct(&etat, &p).await?})))
}

async fn lieu_son(State(etat): State<EtatPartage>, Path(nom): Path<String>) -> Result<Response, Erreur> {
    let (f, _) = rendu::lieu_direct(&etat, &nom).await?.ok_or_else(|| refus("lieu inconnu"))?;
    let octets = tokio::fs::read(f).await.map_err(|e| anyhow!("{e}"))?;
    Ok(([(axum::http::header::CONTENT_TYPE, "audio/wav"), (axum::http::header::CACHE_CONTROL, "max-age=86400")], octets).into_response())
}

const AMBIANCES: &str = include_str!("../bibliotheque/ambiances.json");

async fn ambiances() -> Json<Value> {
    Json(serde_json::from_str(AMBIANCES).expect("bibliotheque/ambiances.json invalide"))
}

#[derive(Deserialize)]
struct Moment {
    /// Instant du montage, en secondes (générique exclu).
    t: f64,
}

/// Le plan de cet instant (et les suivants, quelques secondes) en qualité finale, netteté IA comprise.
async fn plan_qualite(State(etat): State<EtatPartage>, Path(id): Path<String>, Query(q): Query<Moment>) -> Reponse {
    Ok(Json(rendu::plan_qualite(&etat, &id, q.t).await?))
}

#[derive(Deserialize)]
struct Essai {
    /// Ambiance de la bibliothèque à essayer ; absente : les réglages actuels du projet.
    #[serde(default)]
    ambiance: String,
}

/// Vingt secondes du premier rush, traitées avec une ambiance (ou les réglages du projet) : on compare à l'oreille.
async fn essai_son(State(etat): State<EtatPartage>, Path(id): Path<String>, Query(q): Query<Essai>) -> Result<Response, Erreur> {
    let p = etat.projet(&id).await?;
    let analyses = etat.analyses_du_projet(&p).await?;
    let (rush, _) = analyses.first().ok_or_else(|| refus("aucun rush prêt"))?;
    if !etat.dossier_travail(&id, rush).join("mezz.mkv").exists() {
        return Err(refus("fichier de travail libéré : il sera recréé au prochain aperçu").into());
    }
    let mut r = p.reglages.clone();
    if !q.ambiance.is_empty() {
        let tout: Value = serde_json::from_str(AMBIANCES).expect("bibliotheque/ambiances.json invalide");
        let a = tout["ambiances"].as_array().into_iter().flatten().find(|a| a["cle"] == q.ambiance.as_str())
            .ok_or_else(|| refus("ambiance inconnue"))?;
        for (k, v) in a["reglages"].as_object().into_iter().flatten() {
            r.insert(k.clone(), v.clone());
        }
    }
    // Un passage parlé : la première phrase gardée du rush, et ce qui suit.
    let ps = decoupe::phrases_projet(&p, &analyses);
    let gardee = |cle: &str| p.montage.as_ref().and_then(|m| m.phrases.iter().find(|d| d.cle == cle)).map(|d| d.garder).unwrap_or(true);
    let debut = ps.iter().find(|ph| &ph.rush == rush && gardee(&ph.cle)).map(|ph| (ph.t0 - 0.3).max(0.0)).unwrap_or(0.0);
    let octets = rendu::essai_son(&etat, &id, rush, debut, 20.0, &r).await?;
    Ok(([(axum::http::header::CONTENT_TYPE, "audio/mpeg")], octets).into_response())
}

async fn looks() -> Json<Value> {
    Json(json!({
        "looks": postprod::looks()["looks"],
        "couleurs": postprod::COULEURS.iter().map(|(c, n, _)| json!({"cle": c, "nom": n})).collect::<Vec<_>>(),
    }))
}

/// Table de couleurs d'une PostProd donnée dans l'adresse (pas celle enregistrée) : pendant qu'on tire un
/// curseur, l'aperçu en direct suit sans attendre l'enregistrement.
async fn table_couleurs(State(etat): State<EtatPartage>, Query(mut pp): Query<PostProd>) -> Result<Response, Erreur> {
    pp.borner();
    let octets = rendu::table_couleurs(&etat, &pp).await?;
    Ok(([(axum::http::header::CONTENT_TYPE, "image/png"), (axum::http::header::CACHE_CONTROL, "max-age=86400")], octets).into_response())
}

async fn changer_postprod(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(mut pp): Json<PostProd>) -> Reponse {
    pp.borner();
    etat.modifier(&id, |p| p.postprod = pp).await?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct InstantImage {
    t: f64,
    #[serde(default)]
    vue: String,
    #[serde(default)]
    rush: String,
    #[serde(default)]
    avant: bool,
}

/// Image de la source à l'instant affiché, sans ou avec la PostProd du projet.
async fn image_postprod(State(etat): State<EtatPartage>, Path(id): Path<String>, Query(q): Query<InstantImage>)
                        -> Result<Response, Erreur> {
    let p = etat.projet(&id).await?;
    let (rush, src) = if q.vue == "origine" {
        (q.rush.clone(), q.t)
    } else {
        let sortie = if q.vue == "rendu" { p.rendu.as_ref() } else { p.apercu.as_ref() };
        let plans = sortie.and_then(|s| s.rapport["plans_detail"].as_array().cloned()).unwrap_or_default();
        let pl = plans.iter().find(|pl| {
            let (t0, d) = (pl["t"].as_f64().unwrap_or(0.0), pl["d"].as_f64().unwrap_or(0.0));
            q.t >= t0 && q.t < t0 + d
        }).ok_or_else(|| anyhow!("instant hors de l'aperçu"))?;
        (pl["rush"].as_str().unwrap_or("").to_string(), pl["src"].as_f64().unwrap_or(0.0) + q.t - pl["t"].as_f64().unwrap_or(0.0))
    };
    let rush = if rush.is_empty() { p.rushs.first().map(|r| r.id.clone()).unwrap_or_default() } else { rush };
    // Le rush vient de l'adresse : il doit être un rush du projet (jamais un chemin).
    if !p.rushs.iter().any(|r| r.id == rush) {
        return Err(refus("rush inconnu"));
    }
    let mezz = etat.dossier_travail(&id, &rush).join("mezz.mkv");
    if !mezz.exists() {
        return Err(refus("fichier de travail libéré : il sera recréé au prochain aperçu"));
    }
    let jpeg = rendu::image_postprod(&mezz, src, &p.postprod, !q.avant).await?;
    Ok(([(axum::http::header::CONTENT_TYPE, "image/jpeg"), (axum::http::header::CACHE_CONTROL, "no-store")], jpeg).into_response())
}

// ---------------------------------------------------------------- corrections de transcription

#[derive(Deserialize)]
struct Correction {
    cle: String,
    texte: String,
}

async fn corriger_phrase(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(c): Json<Correction>) -> Reponse {
    let p = etat.projet(&id).await?;
    let analyses = etat.analyses_du_projet(&p).await?;
    let affichee = decoupe::phrases_projet(&p, &analyses).into_iter().find(|ph| ph.cle == c.cle).ok_or_else(|| anyhow!("phrase introuvable"))?;
    // Le texte d'origine de la phrase affichée : celui de tous ses morceaux quand elle est soudée.
    let brutes = decoupe::phrases_coupees(&p, &analyses);
    let origine_texte = std::iter::once(&affichee.cle).chain(&affichee.fusionnees)
        .filter_map(|c| brutes.iter().find(|b| &b.cle == c).map(|b| b.texte.as_str()))
        .collect::<Vec<_>>().join(" ");
    let texte: String = c.texte.split_whitespace().collect::<Vec<_>>().join(" ");
    let cle = c.cle.clone();
    let avant = affichee.mots.len();
    let apres = if texte.is_empty() { 0 } else { texte.split(' ').count() };
    etat.modifier(&id, move |p| {
        // Le nombre de mots change : les mots retirés des sous-titres et l'emphase, notés par rang, ne valent plus.
        if apres != avant {
            if let Some(d) = p.montage.as_mut().and_then(|m| m.phrases.iter_mut().find(|d| d.cle == cle)) {
                d.masques.clear();
                d.emphase = None;
                d.forces.clear();
            }
        }
        if texte.is_empty() || texte == origine_texte {
            p.corrections.remove(&cle);
        } else {
            p.corrections.insert(cle, texte);
        }
    })
    .await?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct Remplacement {
    cherche: String,
    remplace: String,
    #[serde(default)]
    casse: bool,
}

/// Remplace un mot ou une expression dans toute la transcription (erreur répétée de Whisper).
async fn remplacer_partout(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(r): Json<Remplacement>) -> Reponse {
    let cherche = r.cherche.trim().to_string();
    if cherche.is_empty() {
        return Err(refus("indiquez le texte à chercher"));
    }
    let remplace: String = r.remplace.split_whitespace().collect::<Vec<_>>().join(" ");
    if remplace.is_empty() {
        return Err(refus("indiquez le texte qui remplace ; pour retirer un mot, barrez-le dans l’éditeur de la phrase"));
    }
    let p = etat.projet(&id).await?;
    let ps = decoupe::phrases_projet(&p, &etat.analyses_du_projet(&p).await?);
    let mut changements = Vec::new();
    for ph in &ps {
        let nouveau = remplacer_mots(&ph.texte, &cherche, &remplace, r.casse);
        if nouveau != ph.texte {
            let renumerote = nouveau.split_whitespace().count() != ph.mots.len();
            changements.push((ph.cle.clone(), nouveau, renumerote));
        }
    }
    let n = changements.len();
    etat.modifier(&id, move |p| {
        for (cle, texte, renumerote) in changements {
            // Comme une correction à la main : si le nombre de mots change, les choix notés par rang ne valent plus.
            if renumerote {
                if let Some(d) = p.montage.as_mut().and_then(|m| m.phrases.iter_mut().find(|d| d.cle == cle)) {
                    d.masques.clear();
                    d.emphase = None;
                    d.forces.clear();
                }
            }
            p.corrections.insert(cle, texte);
        }
    })
    .await?;
    Ok(Json(json!({"phrases": n})))
}

/// Remplace `cherche` par `remplace`, seulement là où il forme des mots entiers (« on » ne touche ni « ton » ni
/// « donc »), en tenant compte ou non de la casse.
fn remplacer_mots(texte: &str, cherche: &str, remplace: &str, casse: bool) -> String {
    let (bas, cible) = if casse { (texte.to_string(), cherche.to_string()) } else { (texte.to_lowercase(), cherche.to_lowercase()) };
    // Les minuscules doivent garder la longueur en octets (cas du français courant) ; sinon on ne touche à rien.
    if bas.len() != texte.len() || cible.is_empty() {
        return texte.to_string();
    }
    let lettre = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric());
    let mut sortie = String::new();
    let mut i = 0;
    let mut depuis = 0;
    while let Some(pos) = bas[depuis..].find(&cible) {
        let debut = depuis + pos;
        let fin = debut + cible.len();
        if !texte.is_char_boundary(debut) || !texte.is_char_boundary(fin) {
            return texte.to_string();
        }
        let isole = !lettre(texte[..debut].chars().next_back()) && !lettre(texte[fin..].chars().next());
        if isole {
            sortie.push_str(&texte[i..debut]);
            sortie.push_str(remplace);
            i = fin;
            depuis = fin;
        } else {
            depuis = debut + texte[debut..].chars().next().map_or(1, char::len_utf8);
        }
    }
    sortie.push_str(&texte[i..]);
    sortie
}

#[cfg(test)]
mod tests_remplacer {
    use super::remplacer_mots;

    #[test]
    fn mots_entiers_seulement() {
        assert_eq!(remplacer_mots("on dit donc ton nom, On", "on", "ON", false), "ON dit donc ton nom, ON");
        assert_eq!(remplacer_mots("on dit On", "on", "X", true), "X dit On");
        assert_eq!(remplacer_mots("l'autre côté, autrement", "autre", "même", false), "l'même côté, autrement");
        assert_eq!(remplacer_mots("Dans le bon choix", "dans le", "Pour", false), "Pour bon choix");
        assert_eq!(remplacer_mots("élan élancé", "élan", "envol", false), "envol élancé");
    }
}

// ---------------------------------------------------------------- export et YouTube

#[derive(Deserialize)]
struct DemandeExport {
    preset: String,
}

async fn lancer_export(State(etat): State<EtatPartage>, Path(id): Path<String>, Json(d): Json<DemandeExport>) -> Reponse {
    let p = etat.projet(&id).await?;
    if p.rendu.is_none() {
        return Err(refus("fabriquez d'abord la vidéo finale"));
    }
    if !rendu::PRESETS.iter().any(|(k, _)| *k == d.preset) {
        return Err(refus("préréglage inconnu"));
    }
    etat.file.ajouter(&etat, &id, Genre::Export(d.preset));
    Ok(Json(json!({})))
}

async fn retirer_export(State(etat): State<EtatPartage>, Path((id, eid)): Path<(String, String)>) -> Reponse {
    let fichier = etat
        .modifier(&id, |p| {
            let f = p.exports.iter().find(|e| e.id == eid).map(|e| e.fichier.clone());
            p.exports.retain(|e| e.id != eid);
            f
        })
        .await?;
    if let Some(f) = fichier {
        let _ = tokio::fs::remove_file(etat.dossier_projet(&id).join("sorties").join(f)).await;
    }
    Ok(Json(json!({})))
}

async fn proposer_youtube(State(etat): State<EtatPartage>, Path(id): Path<String>) -> Reponse {
    Ok(Json(youtube::proposer(&etat, &id).await?))
}

async fn publier_youtube(State(etat): State<EtatPartage>, Path(id): Path<String>, entetes: axum::http::HeaderMap,
                         Json(mut pub_): Json<youtube::Publication>) -> Reponse {
    // Le compte : celui demandé, sinon celui de la session, sinon le seul compte autorisé pour YouTube.
    if pub_.compte.is_empty() {
        let session = acces::session(&etat, &entetes).await.and_then(|s| s.email);
        let comptes = etat.parametres.read().await.comptes.clone();
        pub_.compte = session
            .filter(|e| youtube::autorise(&etat, e))
            .or_else(|| comptes.iter().map(|c| c.email.clone()).find(|e| youtube::autorise(&etat, e)))
            .unwrap_or_default();
    }
    if pub_.compte.is_empty() || !youtube::autorise(&etat, &pub_.compte) {
        return Err(refus("aucun compte Google n'a autorisé YouTube : connectez-vous avec Google (Paramètres) et acceptez l'accès à YouTube"));
    }
    let p = etat.projet(&id).await?;
    if !p.exports.iter().any(|e| e.id == pub_.export) {
        return Err(refus("export introuvable"));
    }
    youtube::lancer(&etat, &id, pub_);
    Ok(Json(json!({})))
}
