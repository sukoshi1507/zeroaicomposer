// SPDX-License-Identifier: MIT
//! French, English, Japanese and Simplified Chinese strings.

use zeroaicomposer_core::music::{Timbre, ALL_STYLE_NAMES};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Fr,
    En,
    Ja,
    Zh,
}

pub const LANGS: [Lang; 4] = [Lang::Fr, Lang::En, Lang::Ja, Lang::Zh];

impl Lang {
    /// From a locale such as `fr_FR.UTF-8` or `zh_CN`; anything unknown gives French.
    pub fn from_code(code: &str) -> Lang {
        let c = code.to_lowercase();
        if c.starts_with("en") {
            Lang::En
        } else if c.starts_with("ja") {
            Lang::Ja
        } else if c.starts_with("zh") {
            Lang::Zh
        } else {
            Lang::Fr
        }
    }

    pub fn code(self) -> &'static str {
        ["fr", "en", "ja", "zh"][self as usize]
    }

    pub fn next(self) -> Lang {
        LANGS[(self as usize + 1) % LANGS.len()]
    }

    /// Face of the Noto Sans CJK collection (Han glyphs differ: Japanese = 0, Simplified Chinese = 2).
    pub fn cjk_face(self) -> u32 {
        if self == Lang::Zh {
            2
        } else {
            0
        }
    }
}

macro_rules! strings {
    ($($name:ident: $fr:expr, $en:expr, $ja:expr, $zh:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Str { $($name),* }

        pub const ALL: &[Str] = &[$(Str::$name),*];

        pub fn tr(lang: Lang, s: Str) -> &'static str {
            match s { $(Str::$name => [$fr, $en, $ja, $zh][lang as usize]),* }
        }
    };
}

strings! {
    Badge: "16 styles", "16 styles", "16スタイル", "16 种风格";
    RowStyle: "Style", "Style", "スタイル", "风格";
    RowSecond: "Deuxième style", "Second style", "第2スタイル", "第二风格";
    RowShare: "Sa part", "Its share", "その割合", "它的比例";
    RowBoldness: "Audace", "Boldness", "大胆さ", "大胆程度";
    RowKey: "Tonalité", "Key", "キー", "调性";
    RowVolume: "Volume", "Volume", "音量", "音量";
    RowLength: "Longueur", "Length", "長さ", "长度";
    RowBand: "Arrangement", "Arrangement", "アレンジ", "编曲";
    RowSound: "Son", "Sound", "音源", "音色";
    LengthShort: "Court (8 mes.)", "Short (8 bars)", "短い（8小節）", "短（8小节）";
    LengthMedium: "Moyen (16 mes.)", "Medium (16 bars)", "中（16小節）", "中（16小节）";
    LengthLong: "Long (37 mes.)", "Long (37 bars)", "長い（37小節）", "长（37小节）";
    LengthVeryLong: "Très long (69 mes.)", "Longer (69 bars)", "特長（69小節）", "超长（69小节）";
    LengthEpic: "Épique (101 mes.)", "Epic (101 bars)", "大作（101小節）", "史诗（101小节）";
    Solo: "Solo", "Solo", "ソロ", "独奏";
    Band: "Orchestre", "Band", "バンド", "乐队";
    Loop: "Boucle", "Loop", "ループ", "循环";
    SectionEnd: "Fin", "End", "終", "尾声";
    Preparing: "Prépare...", "Preparing...", "準備中...", "准备中...";
    KeyExport: "Exporter", "Export", "書出し", "导出";
    ExportTitle: "Exporter en", "Export as", "書き出し形式", "导出格式";
    ExportAll: "Tous les formats", "Every format", "すべて", "全部格式";
    Exported: "Exporté :", "Exported:", "書き出しました:", "已导出:";
    ExportFailed: "Échec de l'export", "Could not export", "書き出せません", "导出失败";
    Off: "Non", "Off", "なし", "关";
    Random: "Au hasard", "Random", "ランダム", "随机";
    KeyCompose: "Composer", "Compose", "作曲", "作曲";
    KeyLibrary: "Mélodies", "Library", "保存曲", "曲库";
    KeyHelp: "Aide", "Help", "ヘルプ", "帮助";
    KeyQuit: "Quitter", "Quit", "終了", "退出";
    KeyNew: "Autre", "New", "新曲", "新曲";
    KeySave: "Garder", "Save", "保存", "保存";
    KeyReplay: "Rejouer", "Replay", "再生", "重播";
    KeySurf: "Surf", "Surf", "サーフ", "冲浪";
    SurfHow: "< > ou Z C : changer de couloir", "< > or Z C: change lane", "< > か Z C でレーン移動", "< > 或 Z C：换道";
    SurfTune: "En course, Haut / Bas : caler l'image", "Riding, Up / Down: sync picture", "走行中の上下：映像と音の調整", "行驶中上下：调整画面同步";
    SurfShift: "Image", "Picture", "映像", "画面";
    SurfEasy: "Facile", "Easy", "やさしい", "简单";
    SurfNormal: "Normal", "Normal", "ふつう", "普通";
    SurfExpert: "Expert", "Expert", "エキスパート", "专家";
    SurfCity: "La ville de nuit", "Night city", "夜の街", "夜之城";
    SurfCanyon: "Le canyon au couchant", "Sunset canyon", "夕暮れの峡谷", "落日峡谷";
    SurfOcean: "L'océan et ses îles", "Ocean isles", "海と島々", "海上群岛";
    SurfSpace: "L'anneau dans l'espace", "Space rings", "宇宙のリング", "太空星环";
    SurfRecord: "Record :", "Best:", "ベスト:", "纪录:";
    SurfNoRecord: "Pas encore de record", "No score yet", "記録はまだありません", "还没有纪录";
    SurfNewRecord: "Nouveau record !", "New best!", "新記録！", "新纪录！";
    SurfPick: "< > : niveau     Haut / Bas : monde", "< > : level     Up / Down: world", "< >：難易度    上下：ワールド", "< >：难度    上下：场景";
    SurfGo: "Entrée : partir    Esc : retour", "Enter: go    Esc: back", "Enter：スタート    Esc：戻る", "Enter：出发    Esc：返回";
    SurfAgain: "Ent rejouer   < > niveau   Esc retour", "Ent again   < > level   Esc back", "Ent もう一度  < > 難易度  Esc 戻る", "Ent 再来  < > 难度  Esc 返回";
    SurfReady: "Prêt ?", "Ready?", "準備！", "准备！";
    SurfDone: "Arrivée !", "Finish!", "ゴール！", "到达终点！";
    SurfNotes: "Notes ramassées :", "Notes picked up:", "集めた音符:", "拾到音符:";
    SurfBest: "Meilleur enchaînement :", "Best chain:", "最大コンボ:", "最长连击:";
    SurfBlocks: "Obstacles touchés :", "Blocks hit:", "ぶつかった数:", "撞到障碍:";
    SurfGateHow: "Portiques : passez par la porte verte", "Gates: take the green door", "ゲートは緑の扉を通る", "门：从绿色通道穿过";
    SurfAirHow: "Ravins : les notes en vol comptent triple", "Ravines: notes in flight count triple", "峡谷：空中の音符は3倍", "峡谷：空中音符三倍得分";
    SurfRingHow: "4 anneaux d'affilée : une vrille", "4 rings in a row: a corkscrew", "リング4連続できりもみ", "连续4环：螺旋翻滚";
    SurfRoll: "Vrille !", "Corkscrew!", "きりもみ！", "螺旋翻滚！";
    SurfGates: "Portiques passés :", "Gates passed:", "通ったゲート:", "通过的门:";
    SurfAir: "Notes en vol :", "Notes in flight:", "空中の音符:", "空中音符:";
    SurfRolls: "Vrilles :", "Corkscrews:", "きりもみ:", "螺旋翻滚:";
    SurfAuto: "selon le style", "by style", "スタイル順", "按风格";
    SurfTunnel: "Tunnel", "Tunnel", "トンネル", "隧道";
    SurfClimb: "La montée", "The climb", "上り坂", "爬升";
    SurfFinal: "Final !", "Finale!", "フィナーレ！", "终章！";
    SurfRibbons: "Rubans tenus :", "Ribbons held:", "保ったリボン:", "保持光带:";
    SurfRibbonHow: "Rubans : restez dans leur couloir", "Ribbons: stay in their lane", "リボンはそのレーンを保つ", "光带：保持在该车道";
    SurfChain: "Enchaînement", "Chain", "コンボ", "连击";
    KeyBack: "Retour", "Back", "戻る", "返回";
    KeyPlay: "Écouter", "Play", "再生", "播放";
    KeyDelete: "Effacer", "Delete", "削除", "删除";
    KeyYes: "Oui", "Yes", "はい", "是";
    KeyNo: "Non", "No", "いいえ", "否";
    Composing: "Écrit...", "Writing...", "作曲中...", "创作中...";
    Playing: "Lecture", "Playing", "再生中", "播放中";
    Done: "Fini", "Done", "完了", "完成";
    LibraryTitle: "Mélodies gardées", "Saved melodies", "保存した曲", "已保存的曲子";
    LibraryEmpty: "Aucune mélodie gardée.", "No saved melody yet.", "保存した曲はありません。", "还没有保存的曲子。";
    LibraryHint: "Composez, puis S pour la garder.", "Compose, then press S to keep it.", "作曲してから S で保存します。", "作曲后按 S 保存。";
    DeleteAsk: "Effacer cette mélodie ?", "Delete this melody?", "この曲を削除しますか？", "删除这首曲子？";
    Saved: "Gardée :", "Saved:", "保存しました:", "已保存:";
    SaveFailed: "Échec de l'écriture", "Could not save", "保存できません", "保存失败";
    Deleted: "Effacée", "Deleted", "削除しました", "已删除";
    DeleteFailed: "Échec de l'effacement", "Could not delete", "削除できません", "删除失败";
    NoSound: "Aucun lecteur audio trouvé", "No audio player found", "再生ソフトがありません", "找不到音频播放器";
    HelpTagline: "Seize styles, écrits note à note dans votre poche", "Sixteen styles, written note by note in your pocket", "16のスタイルを、手のひらで一音ずつ", "十六种风格，在掌中逐音写成";
    HelpBrainTitle: "Note après note", "Note by note", "一音ずつ", "逐个音符";
    HelpBrain: "160 neurones : ceux qui écrivent ce que vous entendez", "160 neurons: these are writing what you hear", "160個のニューロンが今の曲を書いています", "160 个神经元正在写你听到的曲子";
    HelpStudioTitle: "Le studio", "The studio", "スタジオ", "工作室";
    HelpStudio: "Haut / Bas : choisir une ligne\nGauche / Droite : la changer\n16 styles, un second pour métisser\nAudace : de sage à imprévisible\nEntrée : composer", "Up / Down: pick a line\nLeft / Right: change it\n16 styles, a second one to mix in\nBoldness: from tame to unpredictable\nEnter: compose", "上下：行を選ぶ\n左右：値を変える\n16スタイル、2つ目を混ぜることも\n大胆さ：おとなしくから予測不能まで\nEnter：作曲", "上下：选择一行\n左右：修改数值\n16 种风格，可再混入一种\n大胆程度：从温和到出人意料\nEnter：作曲";
    HelpRollTitle: "Le lecteur", "The player", "プレーヤー", "播放器";
    HelpRoll: "Entrée : autre  S : garder  R : rejouer\nA : orchestre  T : son  O : boucle  G : surf", "Enter: new  S: save  R: replay\nA: band  T: sound  O: loop  G: surf", "Enter:新曲  S:保存  R:再生\nA:バンド T:音源 O:ループ G:サーフ", "Enter:新曲  S:保存  R:重播\nA:乐队  T:音色  O:循环  G:冲浪";
    HelpKeepTitle: "Vos mélodies", "Your melodies", "あなたの曲", "你的曲子";
    HelpKeep: "L : les écouter ou les effacer\nGardées en .mid et .wav\nE : MIDI, NES, Game Boy, Sega", "L: play or delete them\nKept as .mid and .wav\nE: MIDI, NES, Game Boy, Sega", "L：再生・削除\n.mid と .wav で保存\nE：MIDI・NES・GB・セガ", "L：播放或删除\n保存为 .mid 和 .wav\nE：MIDI、NES、GB、世嘉";
    HelpCreditsTitle: "Fait maison", "Home made", "自家製", "原创";
    HelpCredits: "Un réseau maison : 118 538 paramètres\nProfesseur par règles, MIDI et partitions\nSans connexion, sans échantillons", "Our own network: 118,538 parameters\nRule-written teacher, MIDI and scores\nOffline, no samples", "独自ネット：118,538パラメータ\nルールの先生とMIDI・楽譜\n通信もサンプルも不要", "自研网络：118,538 个参数\n规则老师与 MIDI、乐谱\n无需联网，无采样";
    HelpScroller: "ZERO AI COMPOSER ... la musique de cette aide est écrite note à note par le réseau lui-même, avec basse et batterie en plus ... salut à la famille ZeroStack ...", "ZERO AI COMPOSER ... the lead of this tune was written note by note by the network itself, we only added bass and drums ... greetings to the ZeroStack family ...", "ZERO AI COMPOSER ... このヘルプ曲のメロディーはニューラルネット自身が一音ずつ書きました。ベースとドラムは後から追加 ... ZeroStack に感謝 ...", "ZERO AI COMPOSER ... 本帮助曲的主旋律由神经网络逐个音符写成，我们只加了贝斯和鼓 ... 致敬 ZeroStack ...";
    HelpKeys: "< >  scène     M  musique     Esc  fermer", "< >  scene     M  music     Esc  close", "< >  場面     M  音楽     Esc  閉じる", "< >  场景     M  音乐     Esc  关闭";
}

const FR_STYLES: [&str; 16] = [
    "Chiptune",
    "Blues",
    "Classique",
    "Folk",
    "Jeu vidéo",
    "Phonk",
    "Hip-Hop",
    "Jazz",
    "Synthwave",
    "Techno",
    "Reggae",
    "Bossa",
    "Funk",
    "Lo-fi",
    "Rock",
    "Celtique",
];
const EN_STYLES: [&str; 16] = ALL_STYLE_NAMES;
const JA_STYLES: [&str; 16] = [
    "チップチューン",
    "ブルース",
    "クラシック",
    "フォーク",
    "ゲーム",
    "フォンク",
    "ヒップホップ",
    "ジャズ",
    "シンセウェイヴ",
    "テクノ",
    "レゲエ",
    "ボサノヴァ",
    "ファンク",
    "ローファイ",
    "ロック",
    "ケルト",
];
const ZH_STYLES: [&str; 16] = [
    "芯片音乐",
    "布鲁斯",
    "古典",
    "民谣",
    "游戏",
    "Phonk",
    "嘻哈",
    "爵士",
    "合成器浪潮",
    "铁克诺",
    "雷鬼",
    "波萨诺瓦",
    "放克",
    "Lo-fi",
    "摇滚",
    "凯尔特",
];

/// The names of the sounds; products keep theirs in every language.
pub fn sound_name(timbre: Timbre) -> &'static str {
    ["Bontempi", "Chip", "FM", "NES", "Game Boy", "Master System", "Mega Drive"][timbre as usize]
}

pub fn style_name(lang: Lang, style: u8) -> &'static str {
    [FR_STYLES, EN_STYLES, JA_STYLES, ZH_STYLES][lang as usize][usize::from(style) % 16]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_string_exists_in_every_language_and_languages_cycle() {
        for l in LANGS {
            assert!(ALL.iter().all(|s| !tr(l, *s).is_empty()));
            assert_eq!(Lang::from_code(l.code()), l);
        }
        assert_eq!(Lang::Zh.next(), Lang::Fr);
        assert_eq!(Lang::from_code("de_DE"), Lang::Fr);
    }
}
