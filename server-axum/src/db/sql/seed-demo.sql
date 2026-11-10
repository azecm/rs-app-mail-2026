-- 1. Тестовый пользователь (idu = 1)
INSERT INTO emails.users (idu, "name", "password", email, signature)
VALUES (
    1,
    'Demo',
    'demo123',
    'demo@example.com',
    E'--\nС уважением,\nDemo User (Rust Fullstack Mail)'
)
ON CONFLICT (idu) DO NOTHING;

SELECT setval(
    pg_get_serial_sequence('emails.users', 'idu'),
    COALESCE((SELECT MAX(idu) FROM emails.users), 1)
);

-- 2. Тестовые письма во все папки (box 0..3) для idu = 1
INSERT INTO emails.boxes (idu, box, created_at, sender, recipient, subject, "content", source_file, attachments)
VALUES
-- box = 0 (Входящие)
(
    1,
    0,
    NOW() - INTERVAL '10 minutes',
    '{"name": "Rust Team", "address": "news@rust-lang.org"}'::jsonb,
    '{"name": "Demo User", "address": "demo@example.com"}'::jsonb,
    'Добро пожаловать в почтовый клиент на Axum + Leptos',
    'Привет! Интерфейс работает на WebAssembly (Leptos), а бэкенд на Axum 0.8 + PostgreSQL 17.',
    '',
    NULL
),
(
    1,
    0,
    NOW() - INTERVAL '2 hours',
    '{"name": "Tech Lead", "address": "cto@company.ru"}'::jsonb,
    '{"name": "Demo User", "address": "demo@example.com"}'::jsonb,
    'Проверка бинарного протокола Bitcode и SSE',
    'Обмен данными идет через единую RPC-точку с бинарной сериализацией и синхронизацией событий по SSE.',
    '',
    NULL
),
-- box = 1 (Отправленные)
(
    1,
    1,
    NOW() - INTERVAL '1 day',
    '{"name": "Demo User", "address": "demo@example.com"}'::jsonb,
    '{"name": "HR Partner", "address": "hr@tech-team.ru"}'::jsonb,
    'Re: Удаленный парт-тайм (React / Node.js / Rust)',
    'Добрый день! Готов подключиться на 15-20 часов в неделю. Ссылку на демо-стенд в Docker приложил.',
    '',
    NULL
),
-- box = 2 (Черновики)
(
    1,
    2,
    NOW() - INTERVAL '3 hours',
    '{"name": "Demo User", "address": "demo@example.com"}'::jsonb,
    '{"name": "Архитектор", "address": "arch@project.io"}'::jsonb,
    'Черновик: план оптимизации WASM-бандла',
    'Нужно вынести тяжелый парсинг в WebAssembly и настроить профиль opt-level = "z" с LTO.',
    '',
    NULL
),
-- box = 3 (Корзина / Спам)
(
    1,
    3,
    NOW() - INTERVAL '5 days',
    '{"name": "Promo Bot", "address": "spam@promo-mail.net"}'::jsonb,
    '{"name": "Demo User", "address": "demo@example.com"}'::jsonb,
    'Выгодное предложение по облачному хостингу',
    'Тестовое письмо в папке 3 для проверки отображения всех разделов ящика.',
    '',
    NULL
);

-- 3. Иерархическая адресная книга / заметки (emails.notes)
-- Корневые папки (idp = 0): заполнены только label и position
INSERT INTO emails.notes (idn, idp, idu, "position", "label", email, "content", "event")
VALUES
(1, 0, 1, 1, 'Работа и проекты', '', '', NULL),
(2, 0, 1, 2, 'Сообщество Rust', '', '', NULL);

-- Вложенные записи (idp > 0): заполнены email, content и event
INSERT INTO emails.notes (idn, idp, idu, "position", "label", email, "content", "event")
VALUES
(
    3,
    1,
    1,
    1,
    'Tech Lead (CTO)',
    'cto@company.ru',
    'Обсуждение задач по оптимизации фронтенда и бэкенда на Rust (парт-тайм 15-20 ч/нед).',
    '{"date": "2026-12-20", "delta": 2, "period": 1}'::jsonb
),
(
    4,
    1,
    1,
    2,
    'HR Partner',
    'hr@tech-team.ru',
    'Согласование условий договора и графика работы.',
    '{"date": "2026-12-22", "delta": 5, "period": 0}'::jsonb
),
(
    5,
    2,
    1,
    1,
    'Rust News',
    'news@rust-lang.org',
    'Официальная рассылка релизов Rust, Axum и Leptos.',
    NULL
);

-- Синхронизируем последовательность serial4 для idn, чтобы создание новых папок/заметок из UI работало без конфликтов
SELECT setval(
    pg_get_serial_sequence('emails.notes', 'idn'),
    COALESCE((SELECT MAX(idn) FROM emails.notes), 1)
);
