/// Supported display languages. Persisted as a lowercase code string in
/// `sources.yaml` (`AppConfig::language`) rather than this enum directly, so
/// the engine-level config type doesn't depend on the GUI layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
    Es,
    De,
    Fr,
    Zh,
}

impl Lang {
    pub const ALL: &'static [Lang] = &[Lang::En, Lang::Ru, Lang::Es, Lang::De, Lang::Fr, Lang::Zh];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ru => "ru",
            Lang::Es => "es",
            Lang::De => "de",
            Lang::Fr => "fr",
            Lang::Zh => "zh",
        }
    }

    pub fn from_code(code: &str) -> Lang {
        match code {
            "ru" => Lang::Ru,
            "es" => Lang::Es,
            "de" => Lang::De,
            "fr" => Lang::Fr,
            "zh" => Lang::Zh,
            _ => Lang::En,
        }
    }

    /// Label shown in the picker itself — kept as a plain code/native name,
    /// not run through `t()`, since a language's own name isn't "translated".
    pub fn label(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Ru => "RU",
            Lang::Es => "ES",
            Lang::De => "DE",
            Lang::Fr => "FR",
            Lang::Zh => "中文",
        }
    }
}

impl std::fmt::Display for Lang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// (key, en, ru, es, de, fr, zh)
type Row = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str);

const STRINGS: &[Row] = &[
    // screen labels (shown in the titlebar)
    ("screen.home", "home", "главная", "inicio", "start", "accueil", "主页"),
    ("screen.file_check", "file check", "проверка из файла", "comprobación de archivo", "datei-prüfung", "vérification de fichier", "文件检测"),
    ("screen.sources", "sources", "источники", "fuentes", "quellen", "sources", "来源"),
    ("screen.telegram", "telegram / mtproto", "telegram / mtproto", "telegram / mtproto", "telegram / mtproto", "telegram / mtproto", "telegram / mtproto"),
    ("screen.results", "results", "результаты", "resultados", "ergebnisse", "résultats", "结果"),
    ("screen.history", "history", "история", "historial", "verlauf", "historique", "历史"),
    // home screen
    ("home.welcome_title", "Welcome back", "С возвращением", "Bienvenido de nuevo", "Willkommen zurück", "Content de vous revoir", "欢迎回来"),
    ("home.welcome_subtitle", "Choose how you'd like to get proxies to check", "Выберите, как вы хотите получить прокси для проверки", "Elige cómo quieres obtener proxies para comprobar", "Wähle, wie du Proxys zum Prüfen erhalten möchtest", "Choisissez comment obtenir des proxys à vérifier", "选择获取代理进行检测的方式"),
    ("home.sources_title", "Sources & Telegram", "Источники и Telegram", "Fuentes y Telegram", "Quellen & Telegram", "Sources & Telegram", "来源与 Telegram"),
    ("home.sources_desc", "Fetch proxies from web sources or a connected Telegram account", "Получение прокси из веб-источников или подключённого аккаунта Telegram", "Obtén proxies de fuentes web o de una cuenta de Telegram conectada", "Proxys aus Webquellen oder einem verbundenen Telegram-Konto abrufen", "Récupérer des proxys depuis des sources web ou un compte Telegram connecté", "从网络来源或已连接的 Telegram 账户获取代理"),
    ("home.file_title", "Check from file", "Проверка из файла", "Comprobar desde archivo", "Aus Datei prüfen", "Vérifier depuis un fichier", "从文件检测"),
    ("home.file_desc", "Check a proxy list you already have on disk", "Проверка уже имеющегося у вас списка прокси", "Comprueba una lista de proxies que ya tienes en el disco", "Eine bereits vorhandene Proxy-Liste prüfen", "Vérifier une liste de proxies déjà présente sur le disque", "检测本地已有的代理列表"),
    ("home.open", "Open", "Открыть", "Abrir", "Öffnen", "Ouvrir", "打开"),
    // settings screen
    ("settings.file_label", "proxy list file(s) — comma or newline separated", "файл(ы) со списком прокси — через запятую или с новой строки", "archivo(s) de lista de proxies — separados por coma o salto de línea", "proxy-listendatei(en) — durch komma oder zeilenumbruch getrennt", "fichier(s) de liste de proxies — séparés par virgule ou saut de ligne", "代理列表文件（多个用逗号或换行分隔）"),
    ("settings.concurrency_label", "concurrency", "параллельность", "concurrencia", "parallelität", "parallélisme", "并发数"),
    ("settings.timeout_label", "timeout per proxy", "таймаут на прокси", "tiempo de espera por proxy", "timeout pro proxy", "délai par proxy", "每个代理的超时"),
    ("settings.judge_endpoints", "judge endpoints", "эндпоинты проверки", "puntos de verificación", "prüf-endpunkte", "points de vérification", "检测端点"),
    ("settings.start_check", "start check", "начать проверку", "iniciar comprobación", "prüfung starten", "démarrer la vérification", "开始检测"),
    ("settings.err_concurrency", "concurrency must be a positive integer", "параллельность должна быть положительным целым числом", "la concurrencia debe ser un entero positivo", "parallelität muss eine positive ganze zahl sein", "le parallélisme doit être un entier positif", "并发数必须是正整数"),
    ("settings.err_timeout", "timeout must be a duration like 8s or 500ms", "таймаут должен быть длительностью вида 8s или 500ms", "el tiempo de espera debe ser una duración como 8s o 500ms", "timeout muss eine dauer wie 8s oder 500ms sein", "le délai doit être une durée comme 8s ou 500ms", "超时格式应类似 8s 或 500ms"),
    ("settings.err_file_empty", "specify proxy list file(s)", "укажите файл(ы) со списком прокси", "especifique el/los archivo(s) de la lista de proxies", "proxy-listendatei(en) angeben", "spécifiez le(s) fichier(s) de liste de proxies", "请指定代理列表文件"),
    ("settings.err_no_proxies", "no valid proxies found in {} (and no fetched sources)", "в {} не найдено ни одного валидного прокси (и нет прокси из источников)", "no se encontraron proxies válidos en {} (y no hay fuentes obtenidas)", "keine gültigen proxies in {} gefunden (und keine abgerufenen quellen)", "aucun proxy valide trouvé dans {} (et aucune source récupérée)", "在 {} 中未找到有效代理（且没有已获取的来源）"),
    // sources screen
    ("sources.enabled_count", "{} enabled", "{} включено", "{} habilitado(s)", "{} aktiviert", "{} activé(s)", "已启用 {} 个"),
    ("sources.total_fetched", "total fetched", "всего получено", "total obtenido", "insgesamt abgerufen", "total récupéré", "总获取数"),
    ("sources.unique_after_dedup", "unique after dedup", "уникальных после дедупликации", "únicos tras deduplicación", "eindeutig nach deduplizierung", "uniques après déduplication", "去重后唯一数"),
    ("sources.auto_refresh_on", "auto-refresh: on", "автообновление: вкл", "actualización automática: activada", "auto-aktualisierung: an", "actualisation auto : activée", "自动刷新：开"),
    ("sources.auto_refresh_off", "auto-refresh: off", "автообновление: выкл", "actualización automática: desactivada", "auto-aktualisierung: aus", "actualisation auto : désactivée", "自动刷新：关"),
    ("sources.every", "every", "каждые", "cada", "alle", "toutes les", "每"),
    ("sources.min", "{} min", "{} мин", "{} min", "{} min", "{} min", "{} 分钟"),
    ("sources.fetching", "fetching...", "получение...", "obteniendo...", "wird abgerufen…", "récupération…", "正在获取…"),
    ("sources.fetch_now", "fetch now", "получить сейчас", "obtener ahora", "jetzt abrufen", "récupérer maintenant", "立即获取"),
    ("sources.just_now", "just now", "только что", "justo ahora", "gerade eben", "à l'instant", "刚刚"),
    ("sources.error", "error", "ошибка", "error", "fehler", "erreur", "错误"),
    // telegram screen
    ("telegram.title", "Telegram", "Telegram", "Telegram", "Telegram", "Telegram", "Telegram"),
    ("telegram.tagline", "MTProto proxies from channels", "MTProto-прокси из каналов", "Proxies MTProto desde canales", "MTProto-Proxys aus Kanälen", "Proxys MTProto depuis des chaînes", "来自频道的 MTProto 代理"),
    ("telegram.step_connect", "connect", "подключение", "conectar", "verbinden", "connexion", "连接"),
    ("telegram.step_verify", "verify", "проверка", "verificar", "bestätigen", "vérifier", "验证"),
    ("telegram.step_ready", "ready", "готово", "listo", "fertig", "prêt", "就绪"),
    ("telegram.status_not_connected", "not connected", "не подключено", "sin conectar", "nicht verbunden", "non connecté", "未连接"),
    ("telegram.status_pending", "connecting…", "подключение…", "conectando…", "verbindet…", "connexion…", "连接中…"),
    ("telegram.status_connected", "connected", "подключено", "conectado", "verbunden", "connecté", "已连接"),
    ("telegram.intro", "Log in with a Telegram account to pull MTProto proxies from channels you follow.", "Войдите в аккаунт Telegram, чтобы получать MTProto-прокси из каналов, на которые вы подписаны.", "Inicia sesión con una cuenta de Telegram para obtener proxies MTProto de los canales que sigues.", "Melde dich mit einem Telegram-Konto an, um MTProto-Proxys aus Kanälen abzurufen, denen du folgst.", "Connectez-vous avec un compte Telegram pour récupérer des proxys MTProto depuis les chaînes que vous suivez.", "使用 Telegram 账户登录，从你关注的频道获取 MTProto 代理。"),
    ("telegram.code_sent_to", "we sent a login code to {}", "код входа отправлен на {}", "enviamos un código de acceso a {}", "wir haben einen Anmeldecode an {} gesendet", "nous avons envoyé un code de connexion à {}", "登录验证码已发送至 {}"),
    ("telegram.password_prompt", "this account has two-factor authentication enabled", "у этого аккаунта включена двухфакторная аутентификация", "esta cuenta tiene la autenticación de dos factores activada", "für dieses Konto ist die Zwei-Faktor-Authentifizierung aktiviert", "ce compte a l'authentification à deux facteurs activée", "该账户已启用双重验证"),
    ("telegram.api_id", "api id", "api id", "api id", "api id", "api id", "api id"),
    ("telegram.api_hash", "api hash", "api hash", "api hash", "api hash", "api hash", "api hash"),
    ("telegram.cancel", "cancel", "отмена", "cancelar", "abbrechen", "annuler", "取消"),
    ("telegram.channels_heading", "channels", "каналы", "canales", "kanäle", "chaînes", "频道"),
    ("telegram.no_channels", "no channels added yet", "каналы ещё не добавлены", "aún no se han añadido canales", "noch keine Kanäle hinzugefügt", "aucune chaîne ajoutée pour l'instant", "尚未添加频道"),
    ("telegram.phone", "phone number", "номер телефона", "número de teléfono", "telefonnummer", "numéro de téléphone", "电话号码"),
    ("telegram.send_code", "send code", "отправить код", "enviar código", "code senden", "envoyer le code", "发送验证码"),
    ("telegram.code_label", "code (sent via Telegram)", "код (отправлен через Telegram)", "código (enviado por Telegram)", "code (per Telegram gesendet)", "code (envoyé via Telegram)", "验证码（通过 Telegram 发送）"),
    ("telegram.verify_code", "verify code", "проверить код", "verificar código", "code bestätigen", "vérifier le code", "验证代码"),
    ("telegram.password_2fa", "2fa password", "пароль 2fa", "contraseña 2fa", "2fa-passwort", "mot de passe 2fa", "两步验证密码"),
    ("telegram.verify_password", "verify password", "проверить пароль", "verificar contraseña", "passwort bestätigen", "vérifier le mot de passe", "验证密码"),
    ("telegram.connected", "connected to Telegram", "подключено к Telegram", "conectado a Telegram", "mit Telegram verbunden", "connecté à Telegram", "已连接到 Telegram"),
    ("telegram.channel_placeholder", "channel username", "имя канала", "nombre de usuario del canal", "kanal-benutzername", "nom d'utilisateur du canal", "频道用户名"),
    ("telegram.add", "add", "добавить", "añadir", "hinzufügen", "ajouter", "添加"),
    ("telegram.fetch_now", "fetch mtproto proxies now", "получить mtproto-прокси сейчас", "obtener proxies mtproto ahora", "mtproto-proxys jetzt abrufen", "récupérer les proxys mtproto maintenant", "立即获取 mtproto 代理"),
    ("telegram.logout", "log out", "выйти", "cerrar sesión", "abmelden", "se déconnecter", "退出登录"),
    ("telegram.err_api_id_number", "api id must be a number", "api id должен быть числом", "api id debe ser un número", "api id muss eine zahl sein", "l'api id doit être un nombre", "api id 必须是数字"),
    ("telegram.err_fill_fields", "fill in api hash and phone number", "заполните api hash и номер телефона", "complete api hash y número de teléfono", "api hash und telefonnummer ausfüllen", "remplissez l'api hash et le numéro de téléphone", "请填写 api hash 和电话号码"),
    ("telegram.err_not_connected_restart", "not connected — start over", "нет соединения — начните заново", "sin conexión — empiece de nuevo", "nicht verbunden — von vorne beginnen", "non connecté — recommencez", "未连接 — 请重新开始"),
    ("telegram.err_no_login_restart", "no active login — start over", "нет активного входа — начните заново", "sin inicio de sesión activo — empiece de nuevo", "keine aktive anmeldung — von vorne beginnen", "aucune connexion active — recommencez", "没有正在进行的登录 — 请重新开始"),
    ("telegram.err_no_password_step", "no pending password step", "нет ожидающего шага пароля", "no hay paso de contraseña pendiente", "kein ausstehender passwort-schritt", "aucune étape de mot de passe en attente", "没有待处理的密码步骤"),
    ("telegram.err_not_connected_relogin", "not connected — log in again", "нет соединения — войдите заново", "sin conexión — inicie sesión de nuevo", "nicht verbunden — erneut anmelden", "non connecté — reconnectez-vous", "未连接 — 请重新登录"),
    ("telegram.fetched_summary", "fetched {}, unique {}", "получено {}, уникальных {}", "obtenidos {}, únicos {}", "{} abgerufen, {} eindeutig", "{} récupérés, {} uniques", "已获取 {}，唯一 {}"),
    ("telegram.error_prefix", "error: {}", "ошибка: {}", "error: {}", "fehler: {}", "erreur : {}", "错误：{}"),
    // results screen
    ("results.tab_all", "All", "Все", "Todos", "Alle", "Tous", "全部"),
    ("results.tab_alive", "Alive", "Живые", "Vivos", "Aktiv", "Vivants", "存活"),
    ("results.tab_dead", "Dead", "Мёртвые", "Muertos", "Tot", "Morts", "失效"),
    ("results.tab_elite", "Elite", "Элитные", "Élite", "Elite", "Élite", "高匿"),
    ("results.tab_anon", "Anon", "Анон", "Anón", "Anon", "Anon", "匿名"),
    ("results.tab_trans", "Trans", "Прозр", "Trans", "Trans", "Trans", "透明"),
    ("results.stop", "Stop", "Стоп", "Detener", "Stopp", "Arrêter", "停止"),
    ("results.start", "Start", "Старт", "Iniciar", "Start", "Démarrer", "开始"),
    ("results.search_placeholder", "search host:port", "поиск host:port", "buscar host:puerto", "host:port suchen", "rechercher host:port", "搜索 host:port"),
    ("results.export", "Export", "Экспорт", "Exportar", "Exportieren", "Exporter", "导出"),
    ("results.col_hostport", "host:port", "host:port", "host:port", "host:port", "host:port", "host:port"),
    ("results.col_status", "status", "статус", "estado", "status", "statut", "状态"),
    ("results.col_anon", "anon", "анон", "anón", "anon", "anon", "匿名"),
    ("results.col_latency", "latency", "задержка", "latencia", "latenz", "latence", "延迟"),
    ("results.status_alive", "ALIVE", "ЖИВОЙ", "VIVO", "AKTIV", "VIVANT", "存活"),
    ("results.status_dead", "DEAD", "МЁРТВЫЙ", "MUERTO", "TOT", "MORT", "失效"),
    ("results.status_checking", "CHECKING", "ПРОВЕРКА", "COMPROBANDO", "PRÜFUNG", "VÉRIFICATION", "检测中"),
    ("results.stats", "stats", "статистика", "estadísticas", "statistik", "statistiques", "统计"),
    ("results.total", "total", "всего", "total", "gesamt", "total", "总数"),
    ("results.alive", "alive", "живые", "vivos", "aktiv", "vivants", "存活"),
    ("results.dead", "dead", "мёртвые", "muertos", "tot", "morts", "失效"),
    ("results.checking", "checking", "проверка", "comprobando", "prüfung", "vérification", "检测中"),
    ("results.anonymity", "anonymity", "анонимность", "anonimato", "anonymität", "anonymat", "匿名度"),
    ("results.elite", "elite", "элитный", "élite", "elite", "élite", "高匿"),
    ("results.trans", "trans", "прозрачный", "transparente", "transparent", "transparent", "透明"),
    ("results.modal_protocol", "protocol", "протокол", "protocolo", "protokoll", "protocole", "协议"),
    ("results.modal_error", "error", "ошибка", "error", "fehler", "erreur", "错误"),
    ("results.close", "close", "закрыть", "cerrar", "schließen", "fermer", "关闭"),
    ("results.saved_to", "saved to {}", "сохранено в {}", "guardado en {}", "gespeichert unter {}", "enregistré dans {}", "已保存到 {}"),
    ("results.export_failed", "export failed: {}", "ошибка экспорта: {}", "error de exportación: {}", "export fehlgeschlagen: {}", "échec de l'export : {}", "导出失败：{}"),
    ("results.proxies_count", "{} proxies", "{} прокси", "{} proxies", "{} proxys", "{} proxys", "{} 个代理"),
    ("results.checks_per_sec", "checks/sec", "проверок/сек", "comprobaciones/seg", "prüfungen/sek", "vérifs/sec", "检测/秒"),
    ("results.peak", "peak", "пик", "pico", "peak", "pic", "峰值"),
    // history screen
    ("history.col_when", "when", "когда", "cuándo", "wann", "quand", "时间"),
    ("history.col_file", "file", "файл", "archivo", "datei", "fichier", "文件"),
    ("history.col_avg_ms", "avg ms", "ср. мс", "prom ms", "durchschn. ms", "moy ms", "平均延迟"),
    ("history.col_conc", "conc", "паралл", "conc", "parall", "concur", "并发"),
    ("history.clear", "clear history", "очистить историю", "borrar historial", "verlauf löschen", "effacer l'historique", "清除历史"),
];

/// Looks up a translated string by key. Falls back to the key itself if
/// missing (a visibly-wrong string in the UI is a better failure mode than
/// a panic, and makes a missing translation easy to spot).
pub fn t(lang: Lang, key: &str) -> &'static str {
    let Some(row) = STRINGS.iter().find(|r| r.0 == key) else {
        return "?";
    };
    match lang {
        Lang::En => row.1,
        Lang::Ru => row.2,
        Lang::Es => row.3,
        Lang::De => row.4,
        Lang::Fr => row.5,
        Lang::Zh => row.6,
    }
}

/// Same as `t`, but substitutes each `{}` in order with the given args.
pub fn tf(lang: Lang, key: &str, args: &[&str]) -> String {
    let mut out = t(lang, key).to_string();
    for arg in args {
        out = out.replacen("{}", arg, 1);
    }
    out
}
