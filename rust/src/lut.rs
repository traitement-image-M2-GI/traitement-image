//! Amélioration du contraste par LUT (cours 02 « Traitement de base », diapos 8 à 19).
//!
//! Transformation ponctuelle I'(x,y) = T(I(x,y)) : la nouvelle valeur ne dépend que de l'ancienne.
//! T n'a que 256 entrées possibles : on la calcule une fois dans une table (LUT, diapo 11),
//! puis chaque pixel fait une simple lecture LUT[v].
//!
//!   - étirement linéaire (diapo 9)  : T(v) = 255 × (v − min) / (max − min), min et max lus dans l'image
//!   - avec saturation (diapo 13)     : T(v) = 255 × (v − Smin) / (Smax − Smin), ramené dans [0, 255]
//!   - par morceaux (diapos 14-15)    : ligne brisée par (0,0), (r1,s1), (r2,s2)…, (255,255) ;
//!                                      entre (a,A) et (b,B) : T(v) = A + (v − a) × (B − A) / (b − a)
//!   - non linéaire (diapos 16-17)    : gamma 255 × (v/255)^γ ; log 255 × ln(1+v) / ln(256) ;
//!                                      exponentielle 256^(v/255) − 1 ; négatif 255 − v
//!
//! En couleur, la même LUT est appliquée aux trois canaux (min et max pris sur les trois canaux) :
//! les couleurs gardent leur équilibre.

use crate::pnm::{self, Image};
use crate::{verifier_arguments, Resultat};

pub type Lut = [u8; 256];

/// Arrondit et ramène dans [0, 255] (saturation).
fn borner(x: f64) -> u8 {
    x.round().clamp(0.0, 255.0) as u8
}

/// Applique la LUT à chaque valeur de chaque canal.
pub fn appliquer(image: &Image, lut: &Lut) -> Image {
    let pixels = image.pixels.iter().map(|&v| lut[v as usize]).collect();
    Image::depuis_pixels(image.largeur, image.hauteur, image.canaux, pixels).expect("même taille que l'entrée")
}

/// Dynamique [min, max] de l'image, tous canaux confondus.
pub fn dynamique(image: &Image) -> (u8, u8) {
    let min = *image.pixels.iter().min().expect("image non vide");
    let max = *image.pixels.iter().max().expect("image non vide");
    (min, max)
}

/// Étirement linéaire de [min, max] sur [0, 255]. Erreur si l'image est uniforme (max = min).
pub fn etirement(min: u8, max: u8) -> Result<Lut, String> {
    if max == min {
        return Err(format!("image uniforme (toutes les valeurs valent {min}) : dynamique nulle, rien à étirer"));
    }
    Ok(saturation(min, max).expect("min < max"))
}

/// Linéaire avec saturation : [Smin, Smax] étiré sur [0, 255], le reste saturé à 0 ou 255.
pub fn saturation(smin: u8, smax: u8) -> Result<Lut, String> {
    if smin >= smax {
        return Err(format!("il faut Smin < Smax (reçu Smin = {smin}, Smax = {smax})"));
    }
    let mut lut = [0u8; 256];
    for (v, sortie) in lut.iter_mut().enumerate() {
        *sortie = borner(255.0 * (v as f64 - smin as f64) / (smax - smin) as f64);
    }
    Ok(lut)
}

/// Linéaire par morceaux. `points` = [(r1, s1), (r2, s2), …], r croissants (deux r égaux = marche verticale).
/// (0, 0) et (255, 255) sont ajoutés aux extrémités.
pub fn morceaux(points: &[(u8, u8)]) -> Result<Lut, String> {
    let mut tous = vec![(0u8, 0u8)];
    tous.extend_from_slice(points);
    tous.push((255, 255));
    if let Some(w) = tous.windows(2).find(|w| w[1].0 < w[0].0) {
        return Err(format!("les r doivent être croissants : {} puis {}", w[0].0, w[1].0));
    }
    let mut lut = [0u8; 256];
    for (v, sortie) in lut.iter_mut().enumerate() {
        // premier segment (a, A) -> (b, B) de largeur non nulle qui contient v
        let (a, aa, b, bb) = tous
            .windows(2)
            .map(|w| (w[0].0 as f64, w[0].1 as f64, w[1].0 as f64, w[1].1 as f64))
            .find(|&(a, _, b, _)| b > a && v as f64 <= b)
            .expect("le dernier point est (255, 255)");
        // v ≥ a est garanti : les segments sont parcourus dans l'ordre
        *sortie = borner(aa + (v as f64 - a) * (bb - aa) / (b - a));
    }
    Ok(lut)
}

/// Fonctions non linéaires (et le négatif, présenté avec elles diapo 17).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fonction {
    Gamma(f64),
    Logarithme,
    Exponentielle,
    Negatif,
}

pub fn non_lineaire(fonction: Fonction) -> Result<Lut, String> {
    if let Fonction::Gamma(g) = fonction {
        if !(g > 0.0 && g.is_finite()) {
            return Err(format!("γ doit être strictement positif (reçu {g})"));
        }
    }
    let mut lut = [0u8; 256];
    for (v, sortie) in lut.iter_mut().enumerate() {
        let v = v as f64;
        *sortie = borner(match fonction {
            Fonction::Gamma(g) => 255.0 * (v / 255.0).powf(g),
            Fonction::Logarithme => 255.0 * (1.0 + v).ln() / 256f64.ln(),
            Fonction::Exponentielle => 256f64.powf(v / 255.0) - 1.0,
            Fonction::Negatif => 255.0 - v,
        });
    }
    Ok(lut)
}

/// JSON : la courbe T(v) et quelques valeurs (dont la dynamique avant / après).
fn vers_json(lut: &Lut, avant: &Image, apres: &Image, extra: &[String]) -> String {
    let liste = lut.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
    let (a0, a1) = dynamique(avant);
    let (b0, b1) = dynamique(apres);
    let mut valeurs = extra.to_vec();
    valeurs.push(format!("\"dynamique avant\": \"[{a0}, {a1}]\""));
    valeurs.push(format!("\"dynamique après\": \"[{b0}, {b1}]\""));
    format!(
        "{{\n\"courbes\": [{{\"nom\": \"LUT : T(v)\", \"style\": \"ligne\", \"valeurs\": [{liste}]}}],\n\"valeurs\": {{{}}}\n}}\n",
        valeurs.join(", ")
    )
}

/// Lecture, transformation, écriture de l'image et du JSON (commun aux 4 traitements).
fn terminer(args: &[String], image: &Image, lut: &Lut, extra: &[String]) -> Resultat {
    let resultat = appliquer(image, lut);
    pnm::ecrire(&args[1], &resultat)?;
    std::fs::write(&args[2], vers_json(lut, image, &resultat, extra))?;
    Ok(())
}

fn lire_octet(texte: &str, nom: &str) -> Result<u8, String> {
    texte.parse().map_err(|_| format!("{nom} invalide : « {texte} » (entier de 0 à 255 attendu)"))
}

/// `traitements etirement <entrée> <sortie.pnm> <sortie.json>`
pub fn executer_etirement(args: &[String]) -> Resultat {
    verifier_arguments(args, &["entrée", "sortie.pnm", "sortie.json"])?;
    let image = pnm::lire(&args[0])?;
    let (min, max) = dynamique(&image);
    let lut = etirement(min, max)?;
    terminer(args, &image, &lut, &[format!("\"min\": {min}"), format!("\"max\": {max}")])
}

/// `traitements saturation <entrée> <sortie.pnm> <sortie.json> <Smin> <Smax>`
pub fn executer_saturation(args: &[String]) -> Resultat {
    verifier_arguments(args, &["entrée", "sortie.pnm", "sortie.json", "Smin", "Smax"])?;
    let image = pnm::lire(&args[0])?;
    let (smin, smax) = (lire_octet(&args[3], "Smin")?, lire_octet(&args[4], "Smax")?);
    let lut = saturation(smin, smax)?;
    // les valeurs sacrifiées : sous Smin (-> 0) et au-dessus de Smax (-> 255)
    let dessous = image.pixels.iter().filter(|&&v| v < smin).count();
    let dessus = image.pixels.iter().filter(|&&v| v > smax).count();
    let total = image.pixels.len() as f64;
    let extra = [
        format!("\"Smin\": {smin}"),
        format!("\"Smax\": {smax}"),
        format!("\"valeurs < Smin (mises à 0)\": \"{dessous} ({:.1} %)\"", 100.0 * dessous as f64 / total),
        format!("\"valeurs > Smax (mises à 255)\": \"{dessus} ({:.1} %)\"", 100.0 * dessus as f64 / total),
    ];
    terminer(args, &image, &lut, &extra)
}

/// `traitements morceaux <entrée> <sortie.pnm> <sortie.json> <r1,s1,r2,s2,…>`
pub fn executer_morceaux(args: &[String]) -> Resultat {
    verifier_arguments(args, &["entrée", "sortie.pnm", "sortie.json", "points r1,s1,r2,s2,…"])?;
    let image = pnm::lire(&args[0])?;
    let nombres = args[3]
        .split(',')
        .map(|t| lire_octet(t.trim(), "point"))
        .collect::<Result<Vec<u8>, String>>()?;
    if nombres.is_empty() || nombres.len() % 2 != 0 {
        return Err(format!("il faut des couples r,s (nombre pair de valeurs), reçu {} valeur(s)", nombres.len()).into());
    }
    let points: Vec<(u8, u8)> = nombres.chunks(2).map(|c| (c[0], c[1])).collect();
    let lut = morceaux(&points)?;
    let texte = points.iter().map(|(r, s)| format!("({r}, {s})")).collect::<Vec<_>>().join(" ");
    terminer(args, &image, &lut, &[format!("\"points\": \"(0, 0) {texte} (255, 255)\"")])
}

/// `traitements non-lineaire <entrée> <sortie.pnm> <sortie.json> <gamma|logarithme|exponentielle|négatif> <γ>`
pub fn executer_non_lineaire(args: &[String]) -> Resultat {
    verifier_arguments(args, &["entrée", "sortie.pnm", "sortie.json", "fonction (gamma|logarithme|exponentielle|négatif)", "γ"])?;
    let image = pnm::lire(&args[0])?;
    let fonction = match args[3].as_str() {
        "gamma" => {
            let g: f64 = args[4].parse().map_err(|_| format!("γ invalide : « {} » (nombre attendu)", args[4]))?;
            Fonction::Gamma(g)
        }
        "logarithme" => Fonction::Logarithme,
        "exponentielle" => Fonction::Exponentielle,
        "négatif" => Fonction::Negatif,
        autre => return Err(format!("fonction inconnue : « {autre} » (gamma, logarithme, exponentielle ou négatif)").into()),
    };
    let lut = non_lineaire(fonction)?;
    let formule = match fonction {
        Fonction::Gamma(g) => format!("255 × (v / 255)^{g}"),
        Fonction::Logarithme => "255 × ln(1 + v) / ln(256)".into(),
        Fonction::Exponentielle => "256^(v / 255) − 1".into(),
        Fonction::Negatif => "255 − v".into(),
    };
    terminer(args, &image, &lut, &[format!("\"T(v)\": \"{formule}\"")])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gris(pixels: Vec<u8>) -> Image {
        Image::depuis_pixels(pixels.len(), 1, 1, pixels).unwrap()
    }

    #[test]
    fn etirement_exemple() {
        let image = gris(vec![100, 100, 100, 101, 101, 102, 103, 103]);
        let (min, max) = dynamique(&image);
        let r = appliquer(&image, &etirement(min, max).unwrap());
        assert_eq!(r.pixels, vec![0, 0, 0, 85, 85, 170, 255, 255]);
    }

    #[test]
    fn etirement_sans_effet_si_dynamique_complete() {
        // diapo 19 : un pixel à 0 et un à 255 suffisent pour que rien ne change
        let image = gris(vec![0, 100, 110, 120, 130, 255]);
        let (min, max) = dynamique(&image);
        assert_eq!(appliquer(&image, &etirement(min, max).unwrap()), image);
    }

    #[test]
    fn etirement_image_uniforme() {
        assert!(etirement(7, 7).is_err());
    }

    #[test]
    fn saturation_exemple() {
        let image = gris(vec![0, 100, 110, 120, 130, 255]);
        let r = appliquer(&image, &saturation(100, 130).unwrap());
        assert_eq!(r.pixels, vec![0, 0, 85, 170, 255, 255]);
        assert!(saturation(130, 100).is_err() && saturation(50, 50).is_err());
    }

    #[test]
    fn morceaux_exemples() {
        let image = gris(vec![0, 100, 110, 120, 130, 255]);
        // diapo 14 : (100,0) (110,200) (130,255)
        let r = appliquer(&image, &morceaux(&[(100, 0), (110, 200), (130, 255)]).unwrap());
        assert_eq!(r.pixels, vec![0, 0, 200, 228, 255, 255]);
        // diapo 15 : (64,32) (192,224) : pente 0,5 / 1,5 / 0,5
        let lut = morceaux(&[(64, 32), (192, 224)]).unwrap();
        assert_eq!((lut[0], lut[64], lut[128], lut[192], lut[255]), (0, 32, 128, 224, 255));
    }

    #[test]
    fn morceaux_seuillage_et_identite() {
        // marche verticale en 128 : v ≤ 128 -> 0, v > 128 -> 255
        let lut = morceaux(&[(128, 0), (128, 255)]).unwrap();
        assert_eq!((lut[0], lut[128], lut[129], lut[255]), (0, 0, 255, 255));
        // points sur la diagonale : rien ne change
        let id = morceaux(&[(50, 50), (200, 200)]).unwrap();
        assert!(id.iter().enumerate().all(|(v, &t)| v as u8 == t));
        // r décroissants : refusé
        assert!(morceaux(&[(200, 0), (100, 255)]).is_err());
    }

    #[test]
    fn morceaux_points_aux_extremites() {
        // un point en r = 0 ou r = 255 remplace l'extrémité
        let lut = morceaux(&[(0, 50), (255, 200)]).unwrap();
        assert_eq!((lut[0], lut[255]), (50, 200));
    }

    #[test]
    fn non_lineaire_exemples() {
        assert_eq!(non_lineaire(Fonction::Gamma(0.5)).unwrap()[64], 128);
        assert_eq!(non_lineaire(Fonction::Gamma(2.0)).unwrap()[64], 16);
        assert_eq!(non_lineaire(Fonction::Logarithme).unwrap()[15], 128);
        assert_eq!(non_lineaire(Fonction::Exponentielle).unwrap()[128], 15); // inverse du log
        assert_eq!(non_lineaire(Fonction::Negatif).unwrap()[0], 255);
        assert!(non_lineaire(Fonction::Gamma(0.0)).is_err());
    }

    #[test]
    fn non_lineaire_garde_noir_et_blanc() {
        for f in [Fonction::Gamma(0.3), Fonction::Gamma(3.0), Fonction::Logarithme, Fonction::Exponentielle] {
            let lut = non_lineaire(f).unwrap();
            assert_eq!((lut[0], lut[255]), (0, 255), "{f:?}");
        }
    }

    #[test]
    fn couleur_meme_lut_sur_les_trois_canaux() {
        // min et max pris sur les 3 canaux : (100, 150, 200) -> (0, 128, 255)
        let image = Image::depuis_pixels(1, 1, 3, vec![100, 150, 200]).unwrap();
        let (min, max) = dynamique(&image);
        assert_eq!((min, max), (100, 200));
        assert_eq!(appliquer(&image, &etirement(min, max).unwrap()).pixels, vec![0, 128, 255]);
    }
}
