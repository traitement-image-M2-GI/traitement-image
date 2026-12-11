//! Opérations sur les images (cours 02 « Traitement de base », diapos 25 à 30).
//!
//! Pixel à pixel : R(x,y) = opération(F(x,y), G(x,y)) -> les deux images doivent avoir la même taille.
//!   - ET, OU (diapos 25-26) : bit à bit sur les 8 bits (v ET 255 = v, v ET 0 = 0 : masque)
//!   - addition (diapo 27)    : R = min(F + G ; 255)
//!   - soustraction (diapo 28): S = max(F − G ; 0), non commutative ; |F − G| en plus (hors cours)
//!   - moyenne pondérée (diapo 30) : R = a × F + b × G (a + b = 1 : reste dans [0, 255])
//!   - multiplication (diapo 29)   : S = min(F × ratio ; 255)
//!     (la diapo écrit « Max », c'est une coquille : avec max, tout serait ≥ 255)
//!
//! Une image en gris et une en couleur : la grise est convertie en couleur (même valeur dans R, G, B).

use crate::lut::{self, Lut};
use crate::pnm::{self, Image};
use crate::{verifier_arguments, Resultat};

/// Opérations « basiques » sur deux images.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Operation {
    Et,
    Ou,
    Addition,
    SoustractionAB,
    SoustractionBA,
    DifferenceAbsolue,
}

impl Operation {
    /// Valeur exacte (avant saturation), en entier signé.
    fn calculer(self, f: u8, g: u8) -> i32 {
        let (f, g) = (f as i32, g as i32);
        match self {
            Operation::Et => f & g,
            Operation::Ou => f | g,
            Operation::Addition => f + g,
            Operation::SoustractionAB => f - g,
            Operation::SoustractionBA => g - f,
            Operation::DifferenceAbsolue => (f - g).abs(),
        }
    }
}

/// Image grise -> couleur (R = G = B = la valeur grise).
fn vers_couleur(image: &Image) -> Image {
    let pixels = image.pixels.iter().flat_map(|&v| [v, v, v]).collect();
    Image::depuis_pixels(image.largeur, image.hauteur, 3, pixels).expect("même taille")
}

/// Vérifie que les deux images ont la même taille et le même nombre de canaux (gris -> couleur si besoin).
pub fn accorder(a: Image, b: Image) -> Result<(Image, Image), String> {
    if (a.largeur, a.hauteur) != (b.largeur, b.hauteur) {
        return Err(format!(
            "les deux images doivent avoir la même taille : A = {} × {}, B = {} × {}",
            a.largeur, a.hauteur, b.largeur, b.hauteur
        ));
    }
    Ok(match (a.canaux, b.canaux) {
        (1, 3) => (vers_couleur(&a), b),
        (3, 1) => (a, vers_couleur(&b)),
        _ => (a, b),
    })
}

/// Résultat d'une opération pixel à pixel : l'image et le nombre de valeurs saturées (à 0, à 255).
pub struct Resultat2 {
    pub image: Image,
    pub sous_zero: usize,
    pub au_dessus: usize,
}

/// Applique `calcul` à chaque couple de valeurs, puis sature dans [0, 255].
fn pixel_a_pixel(a: &Image, b: &Image, calcul: impl Fn(u8, u8) -> f64) -> Resultat2 {
    let (mut sous_zero, mut au_dessus) = (0, 0);
    let pixels = a
        .pixels
        .iter()
        .zip(&b.pixels)
        .map(|(&f, &g)| {
            let v = calcul(f, g).round();
            if v < 0.0 {
                sous_zero += 1;
            } else if v > 255.0 {
                au_dessus += 1;
            }
            v.clamp(0.0, 255.0) as u8
        })
        .collect();
    let image = Image::depuis_pixels(a.largeur, a.hauteur, a.canaux, pixels).expect("même taille");
    Resultat2 { image, sous_zero, au_dessus }
}

/// Opération basique (images déjà accordées).
pub fn operation(a: &Image, b: &Image, op: Operation) -> Resultat2 {
    pixel_a_pixel(a, b, |f, g| op.calculer(f, g) as f64)
}

/// Moyenne pondérée a × F + b × G (images déjà accordées).
pub fn moyenne_ponderee(fa: &Image, gb: &Image, a: f64, b: f64) -> Resultat2 {
    pixel_a_pixel(fa, gb, |f, g| a * f as f64 + b * g as f64)
}

/// LUT de la multiplication : T(v) = min(v × ratio ; 255).
pub fn table_multiplication(ratio: f64) -> Lut {
    let mut table = [0u8; 256];
    for (v, t) in table.iter_mut().enumerate() {
        *t = (v as f64 * ratio).round().clamp(0.0, 255.0) as u8;
    }
    table
}

/// Valeurs JSON communes : nombre de valeurs saturées (en % de toutes les valeurs).
fn saturees(r: &Resultat2) -> Vec<String> {
    let total = r.image.pixels.len() as f64;
    vec![
        format!("\"valeurs saturées à 255\": \"{} ({:.1} %)\"", r.au_dessus, 100.0 * r.au_dessus as f64 / total),
        format!("\"valeurs bornées à 0\": \"{} ({:.1} %)\"", r.sous_zero, 100.0 * r.sous_zero as f64 / total),
    ]
}

fn ecrire_json(chemin: &str, courbe: Option<&Lut>, valeurs: &[String]) -> Resultat {
    let courbes = match courbe {
        Some(t) => {
            let liste = t.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
            format!("{{\"nom\": \"LUT : T(v)\", \"style\": \"ligne\", \"valeurs\": [{liste}]}}")
        }
        None => String::new(),
    };
    std::fs::write(chemin, format!("{{\n\"courbes\": [{courbes}],\n\"valeurs\": {{{}}}\n}}\n", valeurs.join(", ")))?;
    Ok(())
}

fn lire_reel(texte: &str, nom: &str) -> Result<f64, String> {
    let x: f64 = texte.parse().map_err(|_| format!("{nom} invalide : « {texte} » (nombre attendu)"))?;
    if !x.is_finite() || x < 0.0 {
        return Err(format!("{nom} doit être un nombre positif ou nul (reçu {texte})"));
    }
    Ok(x)
}

/// `traitements operation <A> <B> <sortie.pnm> <sortie.json> <ET|OU|A + B|A - B|B - A||A - B|>`
pub fn executer_operation(args: &[String]) -> Resultat {
    verifier_arguments(args, &["image A", "image B", "sortie.pnm", "sortie.json", "opération (ET|OU|A + B|A - B|B - A||A - B|)"])?;
    let op = match args[4].as_str() {
        "ET" => Operation::Et,
        "OU" => Operation::Ou,
        "A + B" => Operation::Addition,
        "A - B" => Operation::SoustractionAB,
        "B - A" => Operation::SoustractionBA,
        "|A - B|" => Operation::DifferenceAbsolue,
        autre => return Err(format!("opération inconnue : « {autre} » (ET, OU, A + B, A - B, B - A ou |A - B|)").into()),
    };
    let (a, b) = accorder(pnm::lire(&args[0])?, pnm::lire(&args[1])?)?;
    let r = operation(&a, &b, op);
    pnm::ecrire(&args[2], &r.image)?;
    let mut valeurs = vec![format!("\"opération\": \"{}\"", args[4])];
    if matches!(op, Operation::Addition | Operation::SoustractionAB | Operation::SoustractionBA) {
        valeurs.extend(saturees(&r));
    }
    ecrire_json(&args[3], None, &valeurs)
}

/// `traitements moyenne-ponderee <A> <B> <sortie.pnm> <sortie.json> <a> <b>`
pub fn executer_moyenne(args: &[String]) -> Resultat {
    verifier_arguments(args, &["image A", "image B", "sortie.pnm", "sortie.json", "a", "b"])?;
    let (pa, pb) = (lire_reel(&args[4], "a")?, lire_reel(&args[5], "b")?);
    let (a, b) = accorder(pnm::lire(&args[0])?, pnm::lire(&args[1])?)?;
    let r = moyenne_ponderee(&a, &b, pa, pb);
    pnm::ecrire(&args[2], &r.image)?;
    let mut valeurs = vec![format!("\"formule\": \"{pa} × A + {pb} × B\""), format!("\"a + b\": {}", ((pa + pb) * 1e6).round() / 1e6)];
    valeurs.extend(saturees(&r).into_iter().take(1)); // a, b ≥ 0 : jamais sous 0
    ecrire_json(&args[3], None, &valeurs)
}

/// `traitements multiplication <entrée> <sortie.pnm> <sortie.json> <ratio>`
pub fn executer_multiplication(args: &[String]) -> Resultat {
    verifier_arguments(args, &["entrée", "sortie.pnm", "sortie.json", "ratio"])?;
    let ratio = lire_reel(&args[3], "ratio")?;
    let image = pnm::lire(&args[0])?;
    let table = table_multiplication(ratio);
    let resultat = lut::appliquer(&image, &table);
    pnm::ecrire(&args[1], &resultat)?;
    let au_dessus = image.pixels.iter().filter(|&&v| v as f64 * ratio > 255.0).count();
    let r = Resultat2 { image: resultat, sous_zero: 0, au_dessus };
    let mut valeurs = vec![format!("\"T(v)\": \"min(v × {ratio} ; 255)\"")];
    valeurs.extend(saturees(&r).into_iter().take(1));
    ecrire_json(&args[2], Some(&table), &valeurs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gris(pixels: Vec<u8>) -> Image {
        Image::depuis_pixels(pixels.len(), 1, 1, pixels).unwrap()
    }

    #[test]
    fn masque_et_ou() {
        let f = gris(vec![120, 200, 80, 30]);
        let masque = gris(vec![255, 255, 0, 0]);
        assert_eq!(operation(&f, &masque, Operation::Et).image.pixels, vec![120, 200, 0, 0]);
        assert_eq!(operation(&f, &masque, Operation::Ou).image.pixels, vec![255, 255, 80, 30]);
    }

    #[test]
    fn et_bit_a_bit_sur_deux_gris() {
        // 100 = 0110 0100, 60 = 0011 1100 -> ET = 0010 0100 = 36 ; OU = 0111 1100 = 124
        assert_eq!(operation(&gris(vec![100]), &gris(vec![60]), Operation::Et).image.pixels, vec![36]);
        assert_eq!(operation(&gris(vec![100]), &gris(vec![60]), Operation::Ou).image.pixels, vec![124]);
    }

    #[test]
    fn exemple_arithmetique() {
        let f = gris(vec![200, 100, 50, 100]);
        let g = gris(vec![100, 150, 50, 60]);
        let somme = operation(&f, &g, Operation::Addition);
        assert_eq!(somme.image.pixels, vec![255, 250, 100, 160]);
        assert_eq!((somme.au_dessus, somme.sous_zero), (1, 0));
        let ab = operation(&f, &g, Operation::SoustractionAB);
        assert_eq!(ab.image.pixels, vec![100, 0, 0, 40]);
        assert_eq!(ab.sous_zero, 1);
        assert_eq!(operation(&f, &g, Operation::SoustractionBA).image.pixels, vec![0, 50, 0, 0]);
        assert_eq!(operation(&f, &g, Operation::DifferenceAbsolue).image.pixels, vec![100, 50, 0, 40]);
        assert_eq!(moyenne_ponderee(&f, &g, 0.5, 0.5).image.pixels, vec![150, 125, 50, 80]);
    }

    #[test]
    fn moyenne_qui_depasse() {
        // a + b > 1 : on peut dépasser 255 -> saturation
        let r = moyenne_ponderee(&gris(vec![200]), &gris(vec![200]), 1.0, 1.0);
        assert_eq!((r.image.pixels[0], r.au_dessus), (255, 1));
    }

    #[test]
    fn multiplication_exemple() {
        let t = table_multiplication(1.5);
        assert_eq!((t[100], t[120], t[200]), (150, 180, 255));
        assert_eq!(table_multiplication(2.0)[100], 200); // = A + A
        assert_eq!(table_multiplication(0.5)[100], 50);
    }

    #[test]
    fn tailles_differentes_refusees() {
        assert!(accorder(gris(vec![1, 2]), gris(vec![1, 2, 3])).is_err());
    }

    #[test]
    fn gris_et_couleur_accordes() {
        let g = gris(vec![10]);
        let c = Image::depuis_pixels(1, 1, 3, vec![1, 2, 3]).unwrap();
        let (a, b) = accorder(g, c).unwrap();
        assert_eq!((a.canaux, b.canaux), (3, 3));
        assert_eq!(operation(&a, &b, Operation::Addition).image.pixels, vec![11, 12, 13]);
    }
}
