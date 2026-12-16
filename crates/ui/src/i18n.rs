//! Строки интерфейса на русском и английском.
//!
//! Ключ — вариант [`Text`], значение — две строки. Компилятор не даст забыть
//! перевод: `match` обязан покрыть все варианты.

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

    /// Подпись переключателя: показываем язык, на который переключит нажатие.
    pub fn other_code(self) -> &'static str {
        match self.toggled() {
            Self::Ru => "RU",
            Self::En => "EN",
        }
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
    ShellTitle,
    ShellBody,
    DesktopHint,
    Version,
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
        Text::ShellTitle => match lang {
            Lang::Ru => "Каркас готов",
            Lang::En => "Shell is ready",
        },
        Text::ShellBody => match lang {
            Lang::Ru => {
                "Лента, генераторы и звук подключаются следующими фазами. \
                 Оболочка уже повторяет сетку TikTok: вкладки сверху, правый рейл, \
                 нижняя панель, кнопка создания."
            }
            Lang::En => {
                "The feed, generators and sound land in the next phases. \
                 The shell already mirrors TikTok's grid: top tabs, right rail, \
                 bottom bar, create button."
            }
        },
        Text::DesktopHint => match lang {
            Lang::Ru => "Широкий экран: здесь будет веб-макет с панелью комментариев.",
            Lang::En => "Wide screen: the web layout with the comment panel lands here.",
        },
        Text::Version => match lang {
            Lang::Ru => "версия",
            Lang::En => "version",
        },
    }
}
