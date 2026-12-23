//! Livsmedelsverket's dietary advice for adults (Kostråd för vuxna, April 2025,
//! built on the Nordic Nutrition Recommendations 2023): the basis of Balans, its
//! tips and the advice page. Each piece says what we measure for it and links to
//! Livsmedelsverket's page; wording kept close to theirs. Ported from Food's
//! `src/lib/advice.ts` (Food's ARCHITECTURE, "Kostråd").

use serde::Serialize;

use super::format::{Lang, lang};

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
    /// Title, text and measure in the language shown; the English is our translation.
    pub fn shown(&self) -> [&'static str; 3] {
        match lang() {
            Lang::Sv => [self.title, self.text, self.measure],
            Lang::En => english(self.key),
        }
    }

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

fn english(key: &str) -> [&'static str; 3] {
    match key {
        "greens" => [
            "Eat plenty of vegetables, fruit and berries – at least 500 grams a day",
            "Preferably more, in many colours and kinds. Coarse vegetables such as root vegetables, cabbage, broccoli and onions are extra good. Potatoes, legumes and juice don’t count towards the 500 grams.",
            "Greens: grams of vegetables, root vegetables, fruit and berries today. Colours: how many of the five colours you have eaten today.",
        ],
        "legumes" => [
            "Eat beans, peas and lentils often – preferably every day",
            "Legumes give protein, iron, zinc, folate and fibre, and can replace some of the meat.",
            "Variety: days with legumes in the last 7 days.",
        ],
        "wholegrain" => [
            "Choose wholegrain bread, pasta and grains – about 90 grams a day",
            "Crispbread, oats, wholegrain pasta, bulgur, wheat berries and barley. Two slices of crispbread and a serving of porridge are about half.",
            "Wholegrain: grams of wholegrain today, from the Swedish Food Agency’s values for what you have eaten.",
        ],
        "fish" => [
            "Eat fish and shellfish two to three times a week",
            "Vary between oily and lean kinds, and choose ecolabelled. Fish gives vitamin D, iodine and selenium.",
            "Variety: days with fish or shellfish in the last 7 days.",
        ],
        "meat" => [
            "Eat no more than 350 grams of red meat a week, and only a little processed meat",
            "350 grams cooked is about 400–500 grams raw. Chicken and other poultry don’t count, but processed poultry does.",
            "Good choices: a tip when the week has had more than 500 g of red and processed meat (raw weight), and a deduction for processed meat.",
        ],
        "dairy" => [
            "Eat dairy products every day – preferably unsweetened, low-fat and fermented",
            "Soured milk, yoghurt and milk: 3.5–5 dl a day is enough for calcium, iodine and B12. If you choose plant-based, choose fortified.",
            "Nutrients: calcium, B12 and vitamin D. Saturated fat and sugar under Good choices.",
        ],
        "fat" => [
            "Choose rapeseed oil and liquid fats for cooking and on sandwiches",
            "Swap some saturated fat for unsaturated: oil instead of butter, cream and coconut fat.",
            "Good choices: a deduction when saturated fat is over 10% of the day’s energy.",
        ],
        "nuts" => [
            "Eat two to three tablespoons of unsalted nuts a day",
            "20–30 grams of nuts a day lowers the risk of cardiovascular disease. Seeds are good too.",
            "Variety: a tip when the week has had few nuts, and nuts count as different plants.",
        ],
        "salt" => [
            "Cut down on salt – at most 6 grams a day – and choose salt with iodine",
            "Most of the salt comes from bread, cheese, cold cuts, sauces and ready meals.",
            "Good choices: a deduction for salt over 6 g.",
        ],
        "sweets" => [
            "Go easy on the sweet, salty and fatty – soft drinks, sweets and snacks",
            "See it as food for now and then, not every day. Free sugar (added, and in honey, syrup and juice) should be under 10% of the energy.",
            "Good choices: a deduction for free sugar over 10% of the day’s energy, and for sweets and treats. “Treat” is shown on such food.",
        ],
        "alcohol" => [
            "Go easy on alcohol",
            "There is no safe limit: for your health, less is better.",
            "Good choices: a deduction for alcohol.",
        ],
        "plate" => [
            "The plate model: mostly vegetables, then potatoes, pasta or grains, least meat, fish or beans",
            "If you move little, vegetables can fill half the plate. Meat, fish, eggs or legumes are about a fifth.",
            "Not counted in numbers (a recipe’s amounts are raw, the plate is cooked food), but a good rule of thumb when serving. The Greens part of Balance follows the same idea.",
        ],
        "nutrients" => [
            "Get your vitamins and minerals according to the nutrition recommendations",
            "The Nordic Nutrition Recommendations (NNR 2023) are Sweden’s official ones. Needs differ between women and men.",
            "Nutrients: how much of the daily need of eleven vitamins and minerals you have had, for the sex and age in your profile.",
        ],
        _ => ["", "", ""],
    }
}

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
                .all(|a| english(a.key).iter().all(|t| !t.is_empty()))
        );
        assert!(
            ADVICE
                .iter()
                .all(|a| !a.title.is_empty() && a.path.ends_with('/'))
        );
    }
}
