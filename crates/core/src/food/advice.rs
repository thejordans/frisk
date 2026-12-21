//! Livsmedelsverket's dietary advice for adults (Kostråd för vuxna, April 2025,
//! built on the Nordic Nutrition Recommendations 2023): the basis of Balans, its
//! tips and the advice page. Each piece says what we measure for it and links to
//! Livsmedelsverket's page; wording kept close to theirs. Ported from Food's
//! `src/lib/advice.ts` (Food's ARCHITECTURE, "Kostråd").

use serde::Serialize;

const LMV: &str = "https://www.livsmedelsverket.se/matvanor-halsa--miljo/kostrad";

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Advice {
    pub key: &'static str,
    /// The advice in a line, as Livsmedelsverket puts it.
    pub title: &'static str,
    /// More, and what counts.
    pub text: &'static str,
    /// How Balans follows it.
    pub measure: &'static str,
    /// The page's path after `LMV`.
    pub path: &'static str,
}

impl Advice {
    pub fn url(&self) -> String {
        format!("{LMV}{}", self.path)
    }
}

pub const ADVICE: &[Advice] = &[
    Advice {
        key: "greens",
        title: "Ät mycket grönsaker, frukt och bär – minst 500 gram om dagen",
        text: "Gärna mer, och gärna färgglatt och olika sorter. Grova grönsaker som rotfrukter, kål, broccoli och lök är extra bra. Potatis, baljväxter och juice räknas inte in i de 500 grammen.",
        measure: "Grönt: gram grönsaker, rotfrukter, frukt och bär idag. Färger: hur många av de fem färgerna du ätit idag.",
        path: "/kostrad-vuxna/gronsaker-frukt-och-bar/",
    },
    Advice {
        key: "legumes",
        title: "Ät bönor, ärter och linser ofta – gärna varje dag",
        text: "Baljväxter ger protein, järn, zink, folat och fibrer och kan ersätta en del av köttet.",
        measure: "Variation: dagar med baljväxter de senaste 7 dagarna.",
        path: "/kostrad-vuxna/bonor-arter-och-linser/",
    },
    Advice {
        key: "wholegrain",
        title: "Välj fullkorn när du äter bröd, pasta och gryn – ungefär 90 gram om dagen",
        text: "Knäckebröd, havregryn, fullkornspasta, bulgur, matvete och matkorn. Två skivor knäcke och en portion gröt är ungefär hälften.",
        measure: "Fullkorn: gram fullkorn idag, från Livsmedelsverkets värden för det du ätit.",
        path: "/kostrad-vuxna/Fullkorn/",
    },
    Advice {
        key: "fish",
        title: "Ät gärna fisk och skaldjur två till tre gånger i veckan",
        text: "Variera mellan feta och magra sorter, och välj miljömärkt. Fisk ger D-vitamin, jod och selen.",
        measure: "Variation: dagar med fisk eller skaldjur de senaste 7 dagarna.",
        path: "/kostrad-vuxna/fisk/",
    },
    Advice {
        key: "meat",
        title: "Ät inte mer än 350 gram rött kött i veckan, och bara lite chark",
        text: "350 gram tillagat är ungefär 400–500 gram rått. Kyckling och annan fågel räknas inte in, men chark av fågel gör det.",
        measure: "Bra val: tips när veckan haft mer än 500 g rött kött och chark (rå vikt), och avdrag för chark.",
        path: "/kostrad-vuxna/kott-och-chark/",
    },
    Advice {
        key: "dairy",
        title: "Ät mejeriprodukter varje dag – gärna osötade, lätta och syrade",
        text: "Fil, yoghurt och mjölk, 3,5–5 dl om dagen räcker för kalcium, jod och B12. Väljer du växtbaserat: välj berikat.",
        measure: "Näring: kalcium, B12 och D-vitamin. Mättat fett och socker under Bra val.",
        path: "/kostrad-vuxna/mejeriprodukter/",
    },
    Advice {
        key: "fat",
        title: "Välj rapsolja och flytande matfett i matlagning och på smörgås",
        text: "Byt en del mättat fett mot omättat: olja i stället för smör, grädde och kokosfett.",
        measure: "Bra val: avdrag när mättat fett är över 10 % av dagens energi.",
        path: "/kostrad-vuxna/matfetter/",
    },
    Advice {
        key: "nuts",
        title: "Ät gärna två–tre matskedar osaltade nötter om dagen",
        text: "20–30 gram nötter om dagen minskar risken för hjärt- och kärlsjukdom. Fröer är också bra.",
        measure: "Variation: tips när veckan haft lite nötter, och nötter räknas som olika växter.",
        path: "/kostrad-vuxna/notter-och-fron/",
    },
    Advice {
        key: "salt",
        title: "Dra ner på saltet – högst 6 gram om dagen – och välj salt med jod",
        text: "Det mesta saltet kommer från bröd, ost, chark, såser och färdigmat.",
        measure: "Bra val: avdrag för salt över 6 g.",
        path: "/kostrad-vuxna/salt/",
    },
    Advice {
        key: "sweets",
        title: "Håll igen på det söta, salta och feta – läsk, sötsaker och snacks",
        text: "Se det som sällanmat, inte vardagsmat. Fritt socker (tillsatt, och det i honung, sirap och juice) bör vara under 10 % av energin.",
        measure: "Bra val: avdrag för fritt socker över 10 % av dagens energi, och för godis & fika. \"Unna dig\" visas på sådant.",
        path: "/kostrad-vuxna/lask-sotsaker-och-snacks/",
    },
    Advice {
        key: "alcohol",
        title: "Håll igen på alkohol",
        text: "Det finns ingen säker gräns: för hälsan är mindre bättre.",
        measure: "Bra val: avdrag för alkohol.",
        path: "/kostrad-vuxna/alkohol/",
    },
    Advice {
        key: "plate",
        title: "Tallriksmodellen: mest grönsaker, sedan potatis, pasta eller gryn, minst kött, fisk eller bönor",
        text: "Rör du dig lite kan grönsakerna fylla halva tallriken. Kött, fisk, ägg eller baljväxter är ungefär en femtedel.",
        measure: "Räknas inte i siffror (receptens mängder är okokta, tallriken är lagad mat), men är en bra tumregel när du lägger upp maten. Grönt-delen av Balans följer samma tanke.",
        path: "/tallriksmodellen/",
    },
    Advice {
        key: "nutrients",
        title: "Få i dig vitaminer och mineraler enligt näringsrekommendationerna",
        text: "De nordiska näringsrekommendationerna (NNR 2023) är Sveriges officiella. Behoven skiljer sig mellan kvinnor och män.",
        measure: "Näring: hur mycket av dagsbehovet av elva vitaminer och mineraler du fått, efter ditt kön och din ålder i profilen.",
        path: "/naringsrekommendationer/",
    },
];

pub fn advice(key: &str) -> Option<&'static Advice> {
    ADVICE.iter().find(|a| a.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_every_piece_of_advice_with_a_link() {
        assert_eq!(ADVICE.len(), 13);
        assert_eq!(
            advice("fish").unwrap().url(),
            "https://www.livsmedelsverket.se/matvanor-halsa--miljo/kostrad/kostrad-vuxna/fisk/"
        );
        assert!(
            ADVICE
                .iter()
                .all(|a| !a.title.is_empty() && a.path.ends_with('/'))
        );
    }
}
