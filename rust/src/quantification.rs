//! Quantification spatiale et quantification des niveaux (cours 01 « Introduction », diapos 13 à 20).
//!
//! Numérisation = échantillonnage (on découpe l'ESPACE) + quantification (on découpe les VALEURS).
//!
//! Quantification spatiale : chaque bloc k × k devient UN pixel, l'image passe de M × N à M/k × N/k.
//! Le pixel (i, j) du résultat correspond aux colonnes k·i … k·i + k − 1 et aux lignes k·j … k·j + k − 1.
//!   - échantillonnage : on garde un pixel du bloc (haut gauche, centre ou bas droite)
//!   - moyenne         : moyenne des pixels du bloc
//! Un bloc du bord peut être incomplet (taille non divisible par k) : on le garde quand même.
//!
//! Quantification des niveaux : K bits par pixel -> L = 2^K niveaux (diapo 18).
//!   n  = ⌊ v × L / 256 ⌋          numéro de l'intervalle (0 … L − 1), intervalles de largeur 256 / L
//!   v' = n × 255 / (L − 1)        les L niveaux répartis de 0 à 255 (noir reste 0, blanc reste 255)
//! Taille en mémoire : b = M × N × K bits (par canal).

use crate::pnm::{self, Image};
use crate::{verifier_arguments, Resultat};

/// Valeur d'un bloc pour la quantification spatiale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Methode {
    /// Garder un pixel du bloc, à la position (décalage, décalage) depuis son coin haut gauche.
    Echantillonnage(Position),
    /// Moyenne (arrondie) des pixels du bloc.
    Moyenne,
}

/// Pixel gardé dans le bloc (méthode échantillonnage).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Position {
    HautGauche,
    Centre,
    BasDroite,
}

impl Position {
    /// Décalage depuis le coin haut gauche d'un bloc de taille k : 0, k/2 ou k − 1.
    fn decalage(self, k: usize) -> usize {
        match self {
            Position::HautGauche => 0,
            Position::Centre => k / 2,
            Position::BasDroite => k - 1,
        }
    }
}

/// Quantification spatiale par blocs de `k` × `k` (k ≥ 1).
pub fn spatiale(image: &Image, k: usize, methode: Methode) -> Image {
    // arrondi supérieur : le dernier bloc, incomplet, compte aussi
    let largeur = image.largeur.div_ceil(k);
    let hauteur = image.hauteur.div_ceil(k);
    let mut sortie = Image::nouvelle(largeur, hauteur, image.canaux);

    for j in 0..hauteur {
        // lignes du bloc : y0 … y1 − 1 (coupé au bord de l'image)
        let (y0, y1) = (k * j, (k * j + k).min(image.hauteur));
        for i in 0..largeur {
            let (x0, x1) = (k * i, (k * i + k).min(image.largeur));
            for c in 0..image.canaux {
                let v = match methode {
                    Methode::Echantillonnage(position) => {
                        let d = position.decalage(k);
                        // si le pixel choisi sort d'un bloc incomplet, on prend le dernier pixel présent
                        image.valeur((x0 + d).min(x1 - 1), (y0 + d).min(y1 - 1), c)
                    }
                    Methode::Moyenne => {
                        let mut somme = 0u64;
                        for y in y0..y1 {
                            for x in x0..x1 {
                                somme += image.valeur(x, y, c) as u64;
                            }
                        }
                        let n = ((x1 - x0) * (y1 - y0)) as u64;
                        ((somme + n / 2) / n) as u8 // « + n/2 » : arrondi au plus proche
                    }
                };
                sortie.modifier(i, j, c, v);
            }
        }
    }
    sortie
}

/// Table de quantification sur `bits` bits (1 à 8) : lut[v] = v'.
pub fn table_niveaux(bits: u32) -> [u8; 256] {
    let l = 1u32 << bits; // L = 2^K
    let mut lut = [0u8; 256];
    for v in 0..256u32 {
        let n = v * l / 256; // numéro de l'intervalle
        // n × 255 / (L − 1), arrondi au plus proche
        lut[v as usize] = ((n * 255 + (l - 1) / 2) / (l - 1)) as u8;
    }
    lut
}

/// Quantification des niveaux : chaque canal de chaque pixel passe par la table.
pub fn niveaux(image: &Image, bits: u32) -> Image {
    let lut = table_niveaux(bits);
    let pixels = image.pixels.iter().map(|&v| lut[v as usize]).collect();
    Image::depuis_pixels(image.largeur, image.hauteur, image.canaux, pixels).expect("même taille que l'entrée")
}

/// JSON : la fonction de quantification (escalier v -> v') et la taille en mémoire.
fn niveaux_json(image: &Image, bits: u32) -> String {
    let lut = table_niveaux(bits);
    let l = 1u32 << bits;
    let liste = lut.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
    let mut niveaux: Vec<u8> = lut.to_vec();
    niveaux.dedup();
    let niveaux = niveaux.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ");

    // b = M × N × K, multiplié par le nombre de canaux en couleur
    let pixels = (image.nb_pixels() * image.canaux) as u64;
    let (avant, apres) = (pixels * 8, pixels * bits as u64);
    format!(
        "{{\n\"courbes\": [{{\"nom\": \"Fonction de quantification v → v'\", \"style\": \"ligne\", \"valeurs\": [{liste}]}}],\n\
         \"valeurs\": {{\"bits K\": {bits}, \"niveaux L = 2^K\": {l}, \"largeur d'un intervalle\": {largeur}, \
         \"niveaux de sortie\": \"{niveaux}\", \"b avant (8 bits)\": {avant}, \"b après ({bits} bit{pluriel})\": {apres}, \
         \"réduction\": \"÷ {reduction}\"}}\n}}\n",
        largeur = 256 / l,
        pluriel = if bits > 1 { "s" } else { "" },
        reduction = if 8 % bits == 0 { (8 / bits).to_string() } else { format!("{:.2}", 8.0 / bits as f64) },
    )
}

fn lire_methode(methode: &str, position: &str) -> Result<Methode, String> {
    let position = match position {
        "haut gauche" => Position::HautGauche,
        "centre" => Position::Centre,
        "bas droite" => Position::BasDroite,
        autre => return Err(format!("pixel gardé inconnu : « {autre} » (haut gauche, centre ou bas droite)")),
    };
    match methode {
        "échantillonnage" => Ok(Methode::Echantillonnage(position)),
        "moyenne" => Ok(Methode::Moyenne),
        autre => Err(format!("méthode inconnue : « {autre} » (échantillonnage ou moyenne)")),
    }
}

/// `traitements quantification-spatiale <entrée> <sortie.pnm> <taille du bloc> <échantillonnage|moyenne> <haut gauche|centre|bas droite>`
pub fn executer_spatiale(args: &[String]) -> Resultat {
    verifier_arguments(args, &["entrée", "sortie.pnm", "taille du bloc", "méthode (échantillonnage|moyenne)", "pixel gardé (haut gauche|centre|bas droite)"])?;
    let image = pnm::lire(&args[0])?;
    let k: usize = args[2].parse().map_err(|_| format!("taille du bloc invalide : « {} » (entier attendu)", args[2]))?;
    if k < 1 {
        return Err("la taille du bloc doit être ≥ 1".into());
    }
    let methode = lire_methode(&args[3], &args[4])?;
    pnm::ecrire(&args[1], &spatiale(&image, k, methode))?;
    Ok(())
}

/// `traitements quantification-niveaux <entrée> <sortie.pnm> <sortie.json> <bits 1..8>`
pub fn executer_niveaux(args: &[String]) -> Resultat {
    verifier_arguments(args, &["entrée", "sortie.pnm", "sortie.json", "bits par pixel (1 à 8)"])?;
    let image = pnm::lire(&args[0])?;
    let bits: u32 = args[3].parse().map_err(|_| format!("bits invalide : « {} » (entier attendu)", args[3]))?;
    if !(1..=8).contains(&bits) {
        return Err(format!("le nombre de bits doit être entre 1 et 8 (reçu {bits})").into());
    }
    pnm::ecrire(&args[1], &niveaux(&image, bits))?;
    std::fs::write(&args[2], niveaux_json(&image, bits))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La matrice 6 × 6 de l'explication.
    fn matrice() -> Image {
        #[rustfmt::skip]
        let pixels = vec![
             10,  20,  30,  40,  50,  60,
             30,  40,  50,  60,  70,  80,
            100, 110, 120, 130, 140, 150,
            120, 130, 140, 150, 160, 170,
            200, 210, 220, 230, 240, 250,
            220, 230, 240, 250, 250, 250,
        ];
        Image::depuis_pixels(6, 6, 1, pixels).unwrap()
    }

    #[test]
    fn blocs_2x2() {
        let hg = spatiale(&matrice(), 2, Methode::Echantillonnage(Position::HautGauche));
        assert_eq!((hg.largeur, hg.hauteur), (3, 3));
        assert_eq!(hg.pixels, vec![10, 30, 50, 100, 120, 140, 200, 220, 240]);
        let bd = spatiale(&matrice(), 2, Methode::Echantillonnage(Position::BasDroite));
        assert_eq!(bd.pixels, vec![40, 60, 80, 130, 150, 170, 230, 250, 250]);
        let moy = spatiale(&matrice(), 2, Methode::Moyenne);
        assert_eq!(moy.pixels, vec![25, 45, 65, 115, 135, 155, 215, 235, 248]);
    }

    #[test]
    fn blocs_3x3() {
        let moy = spatiale(&matrice(), 3, Methode::Moyenne);
        assert_eq!((moy.largeur, moy.hauteur), (2, 2));
        assert_eq!(moy.pixels, vec![57, 87, 190, 217]);
        let hg = spatiale(&matrice(), 3, Methode::Echantillonnage(Position::HautGauche));
        assert_eq!(hg.pixels, vec![10, 40, 120, 150]);
        let centre = spatiale(&matrice(), 3, Methode::Echantillonnage(Position::Centre));
        assert_eq!(centre.pixels, vec![40, 70, 210, 240]);
    }

    #[test]
    fn rayures_repliement() {
        let rayures = Image::depuis_pixels(8, 1, 1, vec![0, 255, 0, 255, 0, 255, 0, 255]).unwrap();
        let hg = spatiale(&rayures, 2, Methode::Echantillonnage(Position::HautGauche));
        let bd = spatiale(&rayures, 2, Methode::Echantillonnage(Position::BasDroite));
        let moy = spatiale(&rayures, 2, Methode::Moyenne);
        assert_eq!(hg.pixels, vec![0; 4]); // tout noir
        assert_eq!(bd.pixels, vec![255; 4]); // tout blanc
        assert_eq!(moy.pixels, vec![128; 4]); // gris
    }

    #[test]
    fn bloc_incomplet_au_bord() {
        // 6 × 6 avec k = 4 : 2 × 2 blocs, ceux de droite et du bas sont incomplets
        let moy = spatiale(&matrice(), 4, Methode::Moyenne);
        assert_eq!((moy.largeur, moy.hauteur), (2, 2));
        // bloc haut droite : colonnes 4-5, lignes 0-3 -> (50+60+70+80+140+150+160+170) / 8 = 110
        assert_eq!(moy.valeur(1, 0, 0), 110);
        // bas droite (décalage 3) sort du bloc : on prend le dernier pixel présent, (5, 5)
        let bd = spatiale(&matrice(), 4, Methode::Echantillonnage(Position::BasDroite));
        assert_eq!(bd.valeur(1, 1, 0), 250);
    }

    #[test]
    fn bloc_de_1_ne_change_rien() {
        assert_eq!(spatiale(&matrice(), 1, Methode::Moyenne), matrice());
    }

    #[test]
    fn couleur_canal_par_canal() {
        let image = Image::depuis_pixels(2, 1, 3, vec![10, 20, 30, 30, 40, 50]).unwrap();
        let moy = spatiale(&image, 2, Methode::Moyenne);
        assert_eq!(moy.pixels, vec![20, 30, 40]);
    }

    #[test]
    fn niveaux_2_bits_sur_la_matrice() {
        let q = niveaux(&matrice(), 2);
        #[rustfmt::skip]
        let attendu = vec![
              0,   0,   0,   0,   0,   0,
              0,   0,   0,   0,  85,  85,
             85,  85,  85, 170, 170, 170,
             85, 170, 170, 170, 170, 170,
            255, 255, 255, 255, 255, 255,
            255, 255, 255, 255, 255, 255,
        ];
        assert_eq!(q.pixels, attendu);
    }

    #[test]
    fn exemples_de_l_explication() {
        assert_eq!(table_niveaux(2)[100], 85);
        assert_eq!(table_niveaux(3)[100], 109);
        // 1 bit = seuillage à 128
        let t1 = table_niveaux(1);
        assert_eq!((t1[127], t1[128]), (0, 255));
        // 8 bits : rien ne change
        assert!(table_niveaux(8).iter().enumerate().all(|(v, &q)| v as u8 == q));
    }

    #[test]
    fn noir_et_blanc_conserves() {
        for bits in 1..=8 {
            let t = table_niveaux(bits);
            assert_eq!((t[0], t[255]), (0, 255), "bits = {bits}");
        }
    }

    #[test]
    fn json_taille_memoire() {
        let json = niveaux_json(&matrice(), 2);
        assert!(json.contains("\"niveaux L = 2^K\": 4"));
        assert!(json.contains("\"niveaux de sortie\": \"0, 85, 170, 255\""));
        assert!(json.contains("\"b avant (8 bits)\": 288") && json.contains("\"b après (2 bits)\": 72"));
    }
}
