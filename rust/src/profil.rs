//! Profil d'intensité (cours 01 « Introduction », diapos 25 à 28).
//!
//! « Un profil d'intensité d'une ligne dans une image est représenté par des signaux 1D. »
//! On lit les pixels le long d'un segment (x1, y1) -> (x2, y2) et on trace leurs valeurs :
//!   - ligne y0   : de (0, y0) à (largeur - 1, y0)  ->  p(x) = f(x, y0)
//!   - colonne x0 : de (x0, 0) à (x0, hauteur - 1)  ->  p(y) = f(x0, y)
//!   - oblique    : deux points quelconques (diapo 28)
//!
//! Échantillonnage du segment, avec n pas (i = 0 … n) :
//!   x = x1 + i × (x2 - x1) / n      y = y1 + i × (y2 - y1) / n      p(i) = f(arrondi(x), arrondi(y))
//! La seule différence entre les deux méthodes est le nombre de pas n :
//!   - pas en x : n = |x2 - x1|                  x avance de 1 en 1 ; si la droite est raide (|pente| > 1),
//!                                              y saute des lignes : il y a des TROUS (une colonne -> 1 seul pixel)
//!   - DDA      : n = max(|x2 - x1|, |y2 - y1|)  on avance de 1 en 1 selon l'axe le plus long : aucun trou

use crate::pnm::{self, Image};
use crate::{verifier_arguments, Resultat};

/// Un point du profil : numéro du pas, pixel lu, valeurs (1 ou 3 canaux).
pub struct Point {
    pub pas: usize,
    pub x: usize,
    pub y: usize,
    pub valeurs: Vec<u8>,
}

/// Pixels (arrondis) le long du segment, dans l'ordre, y compris ceux hors de l'image.
/// `dda = false` : on avance x de 1 en 1 ; `dda = true` : on avance selon l'axe le plus long.
pub fn echantillonner(x1: i64, y1: i64, x2: i64, y2: i64, dda: bool) -> Vec<(i64, i64)> {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let n = if dda { dx.abs().max(dy.abs()) } else { dx.abs() };
    if n == 0 {
        return vec![(x1, y1)]; // un seul point (segment réduit à un point, ou colonne sans DDA)
    }
    (0..=n)
        .map(|i| {
            let x = x1 as f64 + i as f64 * dx as f64 / n as f64;
            let y = y1 as f64 + i as f64 * dy as f64 / n as f64;
            (x.round() as i64, y.round() as i64)
        })
        .collect()
}

/// Profil de l'image le long du segment. Les pixels hors de l'image sont ignorés.
pub fn profil(image: &Image, x1: i64, y1: i64, x2: i64, y2: i64, dda: bool) -> Vec<Point> {
    let dans_image = |x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < image.largeur && (y as usize) < image.hauteur;
    echantillonner(x1, y1, x2, y2, dda)
        .into_iter()
        .enumerate()
        .filter(|&(_, (x, y))| dans_image(x, y))
        .map(|(pas, (x, y))| {
            let (x, y) = (x as usize, y as usize);
            let valeurs = (0..image.canaux).map(|c| image.valeur(x, y, c)).collect();
            Point { pas, x, y, valeurs }
        })
        .collect()
}

/// Copie de l'image en couleur, avec les pixels lus en rouge (comme le trait des diapos 26 à 28).
pub fn tracer(image: &Image, points: &[Point]) -> Image {
    let mut sortie = Image::nouvelle(image.largeur, image.hauteur, 3);
    for y in 0..image.hauteur {
        for x in 0..image.largeur {
            for c in 0..3 {
                // en gris, la même valeur dans R, G et B
                let v = image.valeur(x, y, if image.est_couleur() { c } else { 0 });
                sortie.modifier(x, y, c, v);
            }
        }
    }
    for p in points {
        sortie.modifier(p.x, p.y, 0, 255);
        sortie.modifier(p.x, p.y, 1, 0);
        sortie.modifier(p.x, p.y, 2, 0);
    }
    sortie
}

/// JSON pour l'interface : une courbe par canal (abscisse = numéro du pas) et quelques valeurs.
fn vers_json(image: &Image, points: &[Point], depart: (i64, i64), arrivee: (i64, i64), dda: bool) -> String {
    let canaux: &[(&str, &str, &str)] = if image.est_couleur() {
        &[("Rouge", "R", "#e34948"), ("Vert", "G", "#008300"), ("Bleu", "B", "#2a78d6")]
    } else {
        &[("Profil d'intensité", "", "")]
    };
    let abscisses = points.iter().map(|p| p.pas.to_string()).collect::<Vec<_>>().join(",");

    let mut courbes = Vec::new();
    let mut valeurs = vec![
        format!("\"départ\": \"({}, {})\"", depart.0, depart.1),
        format!("\"arrivée\": \"({}, {})\"", arrivee.0, arrivee.1),
        format!("\"méthode\": \"{}\"", if dda { "DDA" } else { "pas en x" }),
        format!("\"pixels lus\": {}", points.len()),
    ];
    for (c, &(nom, court, couleur)) in canaux.iter().enumerate() {
        let serie: Vec<u8> = points.iter().map(|p| p.valeurs[c]).collect();
        let liste = serie.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
        let couleur = if couleur.is_empty() { String::new() } else { format!(", \"couleur\": \"{couleur}\"") };
        courbes.push(format!("{{\"nom\": \"{nom}\", \"style\": \"ligne\"{couleur}, \"x\": [{abscisses}], \"valeurs\": [{liste}]}}"));

        let suffixe = if court.is_empty() { String::new() } else { format!(" ({court})") };
        let moyenne = serie.iter().map(|&v| v as f64).sum::<f64>() / serie.len() as f64;
        valeurs.push(format!("\"min{suffixe}\": {}", serie.iter().min().unwrap()));
        valeurs.push(format!("\"max{suffixe}\": {}", serie.iter().max().unwrap()));
        valeurs.push(format!("\"moyenne{suffixe}\": {moyenne:.2}"));
    }
    format!("{{\n\"courbes\": [{}],\n\"valeurs\": {{{}}}\n}}\n", courbes.join(",\n"), valeurs.join(", "))
}

/// `traitements profil <entrée> <sortie.pnm> <sortie.json> <x1> <y1> <x2> <y2> <dda 1|0>`
pub fn executer(args: &[String]) -> Resultat {
    verifier_arguments(args, &["entrée", "sortie.pnm", "sortie.json", "x1", "y1", "x2", "y2", "dda (1|0)"])?;
    let image = pnm::lire(&args[0])?;
    let mut coord = [0i64; 4];
    for (i, nom) in ["x1", "y1", "x2", "y2"].iter().enumerate() {
        coord[i] = args[3 + i].parse().map_err(|_| format!("{nom} invalide : « {} » (entier attendu)", args[3 + i]))?;
    }
    let [x1, y1, x2, y2] = coord;
    let dda = match args[7].as_str() {
        "1" => true,
        "0" => false,
        autre => return Err(format!("dda doit valoir 1 ou 0 (reçu « {autre} »)").into()),
    };

    let points = profil(&image, x1, y1, x2, y2, dda);
    if points.is_empty() {
        return Err(format!(
            "le segment ({x1}, {y1}) -> ({x2}, {y2}) est entièrement hors de l'image ({} × {} : x de 0 à {}, y de 0 à {})",
            image.largeur,
            image.hauteur,
            image.largeur - 1,
            image.hauteur - 1
        )
        .into());
    }
    pnm::ecrire(&args[1], &tracer(&image, &points))?;
    std::fs::write(&args[2], vers_json(&image, &points, (x1, y1), (x2, y2), dda))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'image de l'explication : 3 colonnes × 7 lignes, bande blanche (250) à la ligne 2.
    fn bande() -> Image {
        let mut pixels = vec![10u8; 3 * 7];
        pixels[6..9].copy_from_slice(&[250, 250, 250]);
        Image::depuis_pixels(3, 7, 1, pixels).unwrap()
    }

    fn valeurs(points: &[Point]) -> Vec<u8> {
        points.iter().map(|p| p.valeurs[0]).collect()
    }

    #[test]
    fn exemple_des_arrondis() {
        // segment (0,0) -> (6,2) : y exact 0, .33, .67, 1, 1.33, 1.67, 2
        let y: Vec<i64> = echantillonner(0, 0, 6, 2, true).iter().map(|p| p.1).collect();
        assert_eq!(y, vec![0, 0, 1, 1, 1, 2, 2]);
        // droite peu raide : les deux méthodes donnent le même résultat
        assert_eq!(echantillonner(0, 0, 6, 2, true), echantillonner(0, 0, 6, 2, false));
    }

    #[test]
    fn droite_raide_sans_dda_rate_la_bande() {
        // y = 3x de (0,0) à (2,6) : pas en x -> 3 pixels lus, la bande (ligne 2) n'est pas vue
        let p = profil(&bande(), 0, 0, 2, 6, false);
        assert_eq!(valeurs(&p), vec![10, 10, 10]);
    }

    #[test]
    fn droite_raide_avec_dda_voit_la_bande() {
        let p = profil(&bande(), 0, 0, 2, 6, true);
        assert_eq!(p.len(), 7);
        assert_eq!(valeurs(&p), vec![10, 10, 250, 10, 10, 10, 10]);
    }

    #[test]
    fn colonne() {
        // sans DDA, une colonne se réduit à un seul pixel ; avec DDA, toute la colonne
        assert_eq!(profil(&bande(), 1, 0, 1, 6, false).len(), 1);
        assert_eq!(valeurs(&profil(&bande(), 1, 0, 1, 6, true)), vec![10, 10, 250, 10, 10, 10, 10]);
    }

    #[test]
    fn ligne_et_sens_inverse() {
        let image = Image::depuis_pixels(4, 1, 1, vec![1, 2, 3, 4]).unwrap();
        assert_eq!(valeurs(&profil(&image, 0, 0, 3, 0, true)), vec![1, 2, 3, 4]);
        assert_eq!(valeurs(&profil(&image, 3, 0, 0, 0, true)), vec![4, 3, 2, 1]);
    }

    #[test]
    fn hors_image_ignore() {
        let image = Image::depuis_pixels(4, 1, 1, vec![1, 2, 3, 4]).unwrap();
        let p = profil(&image, 2, 0, 100, 0, true);
        assert_eq!(valeurs(&p), vec![3, 4]);
        assert_eq!((p[0].pas, p[1].pas), (0, 1));
        assert!(profil(&image, 10, 10, 20, 10, true).is_empty());
    }

    #[test]
    fn couleur_trois_canaux_et_trace_rouge() {
        let image = Image::depuis_pixels(2, 1, 3, vec![200, 100, 50, 0, 255, 0]).unwrap();
        let p = profil(&image, 0, 0, 0, 0, true);
        assert_eq!(p[0].valeurs, vec![200, 100, 50]);
        let trace = tracer(&image, &p);
        assert_eq!(trace.pixels, vec![255, 0, 0, 0, 255, 0]);
    }

    #[test]
    fn json_une_courbe_en_gris() {
        let p = profil(&bande(), 1, 0, 1, 6, true);
        let json = vers_json(&bande(), &p, (1, 0), (1, 6), true);
        assert!(json.contains("\"max\": 250") && json.contains("\"pixels lus\": 7"));
        assert_eq!(json.matches("\"nom\"").count(), 1);
    }
}
