//! Cours 01 « Introduction » : canaux d'une image couleur et conversion en niveaux de gris.
//!
//! Diapo 6 : une image couleur, c'est TROIS images I_R(x,y), I_G(x,y), I_B(x,y).
//! Diapo 7 : « View Band › Red/Green/Blue » et « Convert › Color to Gray ».
//!
//! Séparation : I_R(x,y) = composante 0 du pixel, I_G = composante 1, I_B = composante 2.
//! Conversion en gris :
//!   - luminance (UIT-R BT.601) : Y = 0,299 R + 0,587 G + 0,114 B  (sensibilité de l'œil)
//!   - moyenne                  : Y = (R + G + B) / 3
//! Dans les deux cas la somme des poids vaut 1 : le résultat reste dans [0, 255].

use crate::gris;
use crate::pnm::{self, Image};
use crate::{verifier_arguments, Resultat};

/// Numéro de la composante (0, 1, 2) à partir du nom du canal.
fn numero_canal(nom: &str) -> Result<usize, String> {
    match nom {
        "rouge" => Ok(0),
        "vert" => Ok(1),
        "bleu" => Ok(2),
        autre => Err(format!("canal inconnu : « {autre} » (rouge, vert ou bleu)")),
    }
}

/// Extrait le canal `c` (0 = R, 1 = G, 2 = B) d'une image couleur.
/// - `en_couleur = false` (affichage « gris ») : image en niveaux de gris, valeur = quantité de ce canal ;
/// - `en_couleur = true` (affichage « teinté ») : image couleur où les deux autres canaux sont mis à 0, ex. (R, 0, 0).
pub fn canal(image: &Image, c: usize, en_couleur: bool) -> Image {
    let valeurs = image.pixels.chunks_exact(3).map(|p| p[c]);
    if en_couleur {
        let mut pixels = vec![0u8; image.pixels.len()];
        for (i, v) in valeurs.enumerate() {
            pixels[i * 3 + c] = v;
        }
        Image::depuis_pixels(image.largeur, image.hauteur, 3, pixels).expect("même taille que l'entrée")
    } else {
        Image::depuis_pixels(image.largeur, image.hauteur, 1, valeurs.collect()).expect("même taille que l'entrée")
    }
}

/// Moyenne arrondie des trois composantes. En entiers : (somme + 1) / 3 arrondit au plus proche.
pub fn moyenne(r: u8, g: u8, b: u8) -> u8 {
    ((r as u16 + g as u16 + b as u16 + 1) / 3) as u8
}

/// Conversion couleur -> gris. `methode` : « luminance » (BT.601) ou « moyenne ».
pub fn vers_gris(image: &Image, methode: &str) -> Result<Image, String> {
    let formule: fn(u8, u8, u8) -> u8 = match methode {
        "luminance" => gris::luminance,
        "moyenne" => moyenne,
        autre => return Err(format!("méthode inconnue : « {autre} » (luminance ou moyenne)")),
    };
    let pixels = image.pixels.chunks_exact(3).map(|p| formule(p[0], p[1], p[2])).collect();
    Ok(Image::depuis_pixels(image.largeur, image.hauteur, 1, pixels).expect("même nombre de pixels"))
}

/// Lit l'entrée et vérifie qu'elle est en couleur (les deux traitements n'ont de sens qu'en RVB).
fn lire_couleur(chemin: &str) -> Result<Image, Box<dyn std::error::Error>> {
    let image = pnm::lire(chemin)?;
    if !image.est_couleur() {
        return Err("une image couleur (PPM) est attendue".into());
    }
    Ok(image)
}

/// `traitements canaux <entrée.ppm> <sortie.pnm> <rouge|vert|bleu> <gris|teinté>`
pub fn executer_canaux(args: &[String]) -> Resultat {
    verifier_arguments(args, &["entrée.ppm", "sortie.pnm", "canal (rouge|vert|bleu)", "affichage (gris|teinté)"])?;
    let image = lire_couleur(&args[0])?;
    let c = numero_canal(&args[2])?;
    let en_couleur = match args[3].as_str() {
        "gris" => false,
        "teinté" => true,
        autre => return Err(format!("affichage inconnu : « {autre} » (gris ou teinté)").into()),
    };
    pnm::ecrire(&args[1], &canal(&image, c, en_couleur))?;
    Ok(())
}

/// `traitements gris <entrée.ppm> <sortie.pgm> <luminance|moyenne>`
pub fn executer_gris(args: &[String]) -> Resultat {
    verifier_arguments(args, &["entrée.ppm", "sortie.pgm", "méthode (luminance|moyenne)"])?;
    let image = lire_couleur(&args[0])?;
    pnm::ecrire(&args[1], &vers_gris(&image, &args[2])?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2 pixels : (200, 100, 50) et (0, 255, 0)
    fn exemple() -> Image {
        Image::depuis_pixels(2, 1, 3, vec![200, 100, 50, 0, 255, 0]).unwrap()
    }

    #[test]
    fn chaque_canal_en_gris() {
        assert_eq!(canal(&exemple(), 0, false).pixels, vec![200, 0]);
        assert_eq!(canal(&exemple(), 1, false).pixels, vec![100, 255]);
        assert_eq!(canal(&exemple(), 2, false).pixels, vec![50, 0]);
        assert_eq!(canal(&exemple(), 0, false).canaux, 1);
    }

    #[test]
    fn canal_en_couleur_garde_une_seule_composante() {
        let vert = canal(&exemple(), 1, true);
        assert_eq!(vert.canaux, 3);
        assert_eq!(vert.pixels, vec![0, 100, 0, 0, 255, 0]);
    }

    #[test]
    fn exemple_du_cours_explique() {
        // (200, 100, 50) : moyenne 116,7 -> 117 ; luminance 124,2 -> 124
        assert_eq!(vers_gris(&exemple(), "moyenne").unwrap().pixels[0], 117);
        assert_eq!(vers_gris(&exemple(), "luminance").unwrap().pixels[0], 124);
    }

    #[test]
    fn couleurs_pures() {
        let image = Image::depuis_pixels(3, 1, 3, vec![255, 0, 0, 0, 255, 0, 0, 0, 255]).unwrap();
        assert_eq!(vers_gris(&image, "moyenne").unwrap().pixels, vec![85, 85, 85]);
        assert_eq!(vers_gris(&image, "luminance").unwrap().pixels, vec![76, 150, 29]);
    }

    #[test]
    fn blanc_reste_blanc() {
        let blanc = Image::depuis_pixels(1, 1, 3, vec![255, 255, 255]).unwrap();
        assert_eq!(vers_gris(&blanc, "moyenne").unwrap().pixels, vec![255]);
        assert_eq!(vers_gris(&blanc, "luminance").unwrap().pixels, vec![255]);
    }
}
