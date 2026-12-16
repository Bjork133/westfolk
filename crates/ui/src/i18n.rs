//! Строки интерфейса на русском и английском.
//!
//! Ключ — вариант [`Text`], значение — две строки. Компилятор не даст забыть
//! перевод: `match` обязан покрыть все варианты.

use westfolk_core::LangPref;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Ru,
    En,
}

impl Lang {
    /// Язык по окружению: русская локаль — русский, иначе английский.
    pub fn from_system() -> Self {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            let Ok(value) = std::env::var(var) else {
                continue;
            };
            if value.is_empty() {
                continue;
            }
            return if value.to_ascii_lowercase().starts_with("ru") {
                Self::Ru
            } else {
                Self::En
            };
        }
        Self::En
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Ru => Self::En,
            Self::En => Self::Ru,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Ru => "RU",
            Self::En => "EN",
        }
    }
}

/// Язык из настройки: `Auto` смотрит на локаль системы.
pub fn resolve(pref: LangPref) -> Lang {
    match pref {
        LangPref::Auto => Lang::from_system(),
        LangPref::Ru => Lang::Ru,
        LangPref::En => Lang::En,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Text {
    ForYou,
    Following,
    Home,
    Friends,
    Create,
    Inbox,
    Profile,
    Search,
    Settings,
    Language,
    Auto,
    Back,
    ActiveAuthors,
    KeyPeriodHours,
    Taste,
    TasteHint,
    Smoothness,
    SmoothnessHint,
    Seed,
    Epoch,
    Version,
    FeedPlaceholder,
    FeedHint,
    DesktopHint,
    Geometry,
    Fractals,
    Noise,
    Morph,
    Comments,
    NoComments,
    CommentHint,
    Send,
    Volume,
    Sound,
    Followers,
    FollowingCount,
    Likes,
    Subscribe,
    Subscribed,
    Saved,
    NoVideos,
    EnglishChance,
    Hue,
    Spread,
    Saturation,
    Lightness,
    Duration,
    Scale,
    Warp,
    Speed,
    Contrast,
    Octaves,
    Symmetry,
    Rings,
    Weight,
    Glow,
    Zoom,
    CenterX,
    CenterY,
    Iterations,
    Shapes,
    Publish,
    SearchHint,
    Authors,
    Videos,
    NothingFound,
    NotifLike,
    NotifComment,
    NotifFollow,
    InboxEmpty,
    Opacity,
    Layer,
    RemoveLayer,
    Root,
    Tempo,
    Brightness,
    NoiseLevel,
    Pad,
    Waveform,
    Arp,
    Listen,
    Hashtag,
    Download,
    CopyLink,
    Sharing,
    Timeline,
    Start,
    End,
    Fade,
    UntilEnd,
    EndKey,
    EditEnd,
}

/// Подпись темы генератора.
pub fn theme_text(theme: westfolk_core::Theme) -> Text {
    match theme {
        westfolk_core::Theme::Geometry => Text::Geometry,
        westfolk_core::Theme::Fractals => Text::Fractals,
        westfolk_core::Theme::Noise => Text::Noise,
        westfolk_core::Theme::Morph => Text::Morph,
    }
}

pub fn tr(lang: Lang, key: Text) -> &'static str {
    match key {
        Text::ForYou => match lang {
            Lang::Ru => "Для тебя",
            Lang::En => "For You",
        },
        Text::Following => match lang {
            Lang::Ru => "Подписки",
            Lang::En => "Following",
        },
        Text::Home => match lang {
            Lang::Ru => "Главная",
            Lang::En => "Home",
        },
        Text::Friends => match lang {
            Lang::Ru => "Друзья",
            Lang::En => "Friends",
        },
        Text::Create => match lang {
            Lang::Ru => "Создать",
            Lang::En => "Create",
        },
        Text::Inbox => match lang {
            Lang::Ru => "Входящие",
            Lang::En => "Inbox",
        },
        Text::Profile => match lang {
            Lang::Ru => "Профиль",
            Lang::En => "Profile",
        },
        Text::Search => match lang {
            Lang::Ru => "Поиск",
            Lang::En => "Search",
        },
        Text::Settings => match lang {
            Lang::Ru => "Настройки",
            Lang::En => "Settings",
        },
        Text::Language => match lang {
            Lang::Ru => "Язык",
            Lang::En => "Language",
        },
        Text::Auto => match lang {
            Lang::Ru => "Авто",
            Lang::En => "Auto",
        },
        Text::Back => match lang {
            Lang::Ru => "Назад",
            Lang::En => "Back",
        },
        Text::ActiveAuthors => match lang {
            Lang::Ru => "Активных авторов",
            Lang::En => "Active authors",
        },
        Text::KeyPeriodHours => match lang {
            Lang::Ru => "Период ключей, ч",
            Lang::En => "Key period, h",
        },
        Text::Taste => match lang {
            Lang::Ru => "Вкус ленты",
            Lang::En => "Feed taste",
        },
        Text::Smoothness => match lang {
            Lang::Ru => "Гладкость шума",
            Lang::En => "Noise smoothness",
        },
        Text::SmoothnessHint => match lang {
            Lang::Ru => "Чем выше, тем меньше разброс цвета между соседними пикселями.",
            Lang::En => "Higher means less colour spread between neighbouring pixels.",
        },
        Text::TasteHint => match lang {
            Lang::Ru => "Чем ближе точка к углу, тем больше этой темы в ленте.",
            Lang::En => "The closer the dot to a corner, the more of that theme in the feed.",
        },
        Text::Seed => match lang {
            Lang::Ru => "Зерно мира",
            Lang::En => "World seed",
        },
        Text::Epoch => match lang {
            Lang::Ru => "Эпоха мира",
            Lang::En => "World epoch",
        },
        Text::Version => match lang {
            Lang::Ru => "версия",
            Lang::En => "version",
        },
        Text::FeedPlaceholder => match lang {
            Lang::Ru => "Лента ещё не собрана",
            Lang::En => "The feed is not built yet",
        },
        Text::FeedHint => match lang {
            Lang::Ru => {
                "Генераторы, звук и симуляция авторов подключаются следующими фазами. \
                 Настройки уже работают: вкус, число активных авторов, период ключей."
            }
            Lang::En => {
                "Generators, sound and the author simulation land in the next phases. \
                 Settings already work: taste, active authors, key period."
            }
        },
        Text::DesktopHint => match lang {
            Lang::Ru => "Широкий экран: здесь будет веб-макет с панелью комментариев.",
            Lang::En => "Wide screen: the web layout with the comment panel lands here.",
        },
        Text::Geometry => match lang {
            Lang::Ru => "Геометрия",
            Lang::En => "Geometry",
        },
        Text::Fractals => match lang {
            Lang::Ru => "Фракталы",
            Lang::En => "Fractals",
        },
        Text::Noise => match lang {
            Lang::Ru => "Шум",
            Lang::En => "Noise",
        },
        Text::Morph => match lang {
            Lang::Ru => "Полиморфизм",
            Lang::En => "Morph",
        },
        Text::Comments => match lang {
            Lang::Ru => "Комментарии",
            Lang::En => "Comments",
        },
        Text::NoComments => match lang {
            Lang::Ru => "Пока никто не написал",
            Lang::En => "No comments yet",
        },
        Text::CommentHint => match lang {
            Lang::Ru => "Добавить комментарий",
            Lang::En => "Add a comment",
        },
        Text::Send => match lang {
            Lang::Ru => "Отправить",
            Lang::En => "Send",
        },
        Text::Volume => match lang {
            Lang::Ru => "Громкость",
            Lang::En => "Volume",
        },
        Text::Sound => match lang {
            Lang::Ru => "Звук",
            Lang::En => "Sound",
        },
        Text::Followers => match lang {
            Lang::Ru => "Подписчики",
            Lang::En => "Followers",
        },
        Text::FollowingCount => match lang {
            Lang::Ru => "Подписки",
            Lang::En => "Following",
        },
        Text::Likes => match lang {
            Lang::Ru => "Лайки",
            Lang::En => "Likes",
        },
        Text::Subscribe => match lang {
            Lang::Ru => "Подписаться",
            Lang::En => "Follow",
        },
        Text::Subscribed => match lang {
            Lang::Ru => "Вы подписаны",
            Lang::En => "Following",
        },
        Text::Saved => match lang {
            Lang::Ru => "Сохранённые",
            Lang::En => "Saved",
        },
        Text::NoVideos => match lang {
            Lang::Ru => "Здесь пока пусто",
            Lang::En => "Nothing here yet",
        },
        Text::EnglishChance => match lang {
            Lang::Ru => "Шанс английского, %",
            Lang::En => "English chance, %",
        },
        Text::Hue => match lang {
            Lang::Ru => "Тон",
            Lang::En => "Hue",
        },
        Text::Spread => match lang {
            Lang::Ru => "Разброс тона",
            Lang::En => "Hue spread",
        },
        Text::Saturation => match lang {
            Lang::Ru => "Насыщенность",
            Lang::En => "Saturation",
        },
        Text::Lightness => match lang {
            Lang::Ru => "Светлота",
            Lang::En => "Lightness",
        },
        Text::Duration => match lang {
            Lang::Ru => "Длительность, с",
            Lang::En => "Duration, s",
        },
        Text::Scale => match lang {
            Lang::Ru => "Масштаб",
            Lang::En => "Scale",
        },
        Text::Warp => match lang {
            Lang::Ru => "Искажение",
            Lang::En => "Warp",
        },
        Text::Speed => match lang {
            Lang::Ru => "Скорость",
            Lang::En => "Speed",
        },
        Text::Contrast => match lang {
            Lang::Ru => "Контраст",
            Lang::En => "Contrast",
        },
        Text::Octaves => match lang {
            Lang::Ru => "Октавы",
            Lang::En => "Octaves",
        },
        Text::Symmetry => match lang {
            Lang::Ru => "Симметрия",
            Lang::En => "Symmetry",
        },
        Text::Rings => match lang {
            Lang::Ru => "Кольца",
            Lang::En => "Rings",
        },
        Text::Weight => match lang {
            Lang::Ru => "Толщина линий",
            Lang::En => "Line weight",
        },
        Text::Glow => match lang {
            Lang::Ru => "Свечение",
            Lang::En => "Glow",
        },
        Text::Zoom => match lang {
            Lang::Ru => "Зум",
            Lang::En => "Zoom",
        },
        Text::CenterX => match lang {
            Lang::Ru => "Центр по X",
            Lang::En => "Center X",
        },
        Text::CenterY => match lang {
            Lang::Ru => "Центр по Y",
            Lang::En => "Center Y",
        },
        Text::Iterations => match lang {
            Lang::Ru => "Итерации",
            Lang::En => "Iterations",
        },
        Text::Shapes => match lang {
            Lang::Ru => "Фигуры",
            Lang::En => "Shapes",
        },
        Text::Publish => match lang {
            Lang::Ru => "Опубликовать",
            Lang::En => "Publish",
        },
        Text::SearchHint => match lang {
            Lang::Ru => "Поиск авторов и видео",
            Lang::En => "Search authors and videos",
        },
        Text::Authors => match lang {
            Lang::Ru => "Авторы",
            Lang::En => "Authors",
        },
        Text::Videos => match lang {
            Lang::Ru => "Видео",
            Lang::En => "Videos",
        },
        Text::NothingFound => match lang {
            Lang::Ru => "Ничего не нашлось",
            Lang::En => "Nothing found",
        },
        Text::NotifLike => match lang {
            Lang::Ru => "лайкнул ваше видео",
            Lang::En => "liked your video",
        },
        Text::NotifComment => match lang {
            Lang::Ru => "прокомментировал ваше видео",
            Lang::En => "commented on your video",
        },
        Text::NotifFollow => match lang {
            Lang::Ru => "подписался на вас",
            Lang::En => "followed you",
        },
        Text::InboxEmpty => match lang {
            Lang::Ru => "Пока тихо. Опубликуй видео — начнут реагировать.",
            Lang::En => "Quiet so far. Publish a video and they will react.",
        },
        Text::Opacity => match lang {
            Lang::Ru => "Прозрачность",
            Lang::En => "Opacity",
        },
        Text::Layer => match lang {
            Lang::Ru => "Слой",
            Lang::En => "Layer",
        },
        Text::RemoveLayer => match lang {
            Lang::Ru => "Удалить слой",
            Lang::En => "Remove layer",
        },
        Text::Root => match lang {
            Lang::Ru => "Тоника, Гц",
            Lang::En => "Root, Hz",
        },
        Text::Tempo => match lang {
            Lang::Ru => "Темп",
            Lang::En => "Tempo",
        },
        Text::Brightness => match lang {
            Lang::Ru => "Яркость",
            Lang::En => "Brightness",
        },
        Text::NoiseLevel => match lang {
            Lang::Ru => "Шум",
            Lang::En => "Noise",
        },
        Text::Pad => match lang {
            Lang::Ru => "Подложка",
            Lang::En => "Pad",
        },
        Text::Waveform => match lang {
            Lang::Ru => "Осциллятор",
            Lang::En => "Waveform",
        },
        Text::Arp => match lang {
            Lang::Ru => "Арпеджио",
            Lang::En => "Arp",
        },
        Text::Listen => match lang {
            Lang::Ru => "Прослушать",
            Lang::En => "Listen",
        },
        Text::Hashtag => match lang {
            Lang::Ru => "Хештег",
            Lang::En => "Hashtag",
        },
        Text::Download => match lang {
            Lang::Ru => "Скачать mp4",
            Lang::En => "Download mp4",
        },
        Text::CopyLink => match lang {
            Lang::Ru => "Скопировать код",
            Lang::En => "Copy code",
        },
        Text::Sharing => match lang {
            Lang::Ru => "Поделиться",
            Lang::En => "Share",
        },
        Text::Timeline => match lang {
            Lang::Ru => "Таймлайн слоя",
            Lang::En => "Layer timeline",
        },
        Text::Start => match lang {
            Lang::Ru => "Начало, с",
            Lang::En => "Start, s",
        },
        Text::End => match lang {
            Lang::Ru => "Конец, с",
            Lang::En => "End, s",
        },
        Text::Fade => match lang {
            Lang::Ru => "Плавность, с",
            Lang::En => "Fade, s",
        },
        Text::UntilEnd => match lang {
            Lang::Ru => "До конца",
            Lang::En => "Until end",
        },
        Text::EndKey => match lang {
            Lang::Ru => "Ключ конца",
            Lang::En => "End key",
        },
        Text::EditEnd => match lang {
            Lang::Ru => "Редактирую конец",
            Lang::En => "Editing the end",
        },
    }
}
