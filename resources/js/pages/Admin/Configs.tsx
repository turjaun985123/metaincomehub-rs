import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import AdminLayout from '../../components/AdminLayout';
import { formatPreviewHtml } from '../../components/telegramPreview';

interface Row {
    id: number;
    [key: string]: string | number | boolean | null;
}

interface Props {
    group: string;
    start_message?: { message_text: string; button_text: string };
    required_config?: { bot_link: string };
    about_config?: { title: string; content: string; icon_class: string };
    home_buttons?: Row[];
    global_methods?: Row[];
    apk_links?: Row[];
    work_methods?: Row[];
    channel_links?: Row[];
    social_links?: Row[];
    reports?: Row[];
    sessions?: Array<{ id: number; title: string }>;
}

const GROUPS: Array<{ key: string; label: string; icon: string }> = [
    { key: 'bot', label: 'Bot & Messages', icon: 'fas fa-robot' },
    { key: 'gate', label: 'Telegram Gate', icon: 'fas fa-door-open' },
    { key: 'about', label: 'About & Home', icon: 'fas fa-house' },
    { key: 'links', label: 'Links', icon: 'fas fa-link' },
    { key: 'methods', label: 'Work Methods', icon: 'fas fa-briefcase' },
    { key: 'payments', label: 'Payment Methods', icon: 'fas fa-credit-card' },
    { key: 'reports', label: 'Reports', icon: 'fas fa-file-lines' },
];

function Section({ title, desc, children }: { title: string; desc: string; children: React.ReactNode }) {
    return (
        <section className="adm-card" style={{ marginBottom: '1.5rem' }}>
            <h2 className="font-display text-lg font-bold">{title}</h2>
            <p className="adm-muted mb-4 text-sm">{desc}</p>
            {children}
        </section>
    );
}

function RowList({
    rows,
    describe,
    deletePath,
}: {
    rows: Row[];
    describe: (row: Row) => string;
    deletePath: (id: number) => string;
}) {
    return (
        <div className="flex flex-col gap-1.5">
            {rows.map((row) => (
                <div key={row.id} className="flex items-center gap-3 text-sm">
                    <span className="min-w-0 flex-1 truncate">{describe(row)}</span>
                    <button
                        type="button"
                        onClick={() => router.post(deletePath(row.id))}
                        style={{ color: '#f87171' }}
                        title="Delete"
                    >
                        <i className="fas fa-trash" />
                    </button>
                </div>
            ))}
            {rows.length === 0 && <p className="adm-muted">None yet.</p>}
        </div>
    );
}

function AddRow({ fields, submitPath }: { fields: Array<[string, string]>; submitPath: string }) {
    const [values, setValues] = useState<Record<string, string>>({});
    return (
        <div className="mt-3 flex flex-wrap gap-2">
            {fields.map(([name, placeholder]) => (
                <input
                    key={name}
                    value={values[name] ?? ''}
                    onChange={(e) => setValues((v) => ({ ...v, [name]: e.target.value }))}
                    placeholder={placeholder}
                    className="adm-input"
                    style={{ minWidth: '8rem', flex: 1, padding: '0.5rem 0.8rem', fontSize: '0.88rem' }}
                />
            ))}
            <button
                type="button"
                onClick={() => {
                    router.post(submitPath, values);
                    setValues({});
                }}
                className="adm-btn adm-btn-accent"
                style={{ padding: '0.5rem 1rem', fontSize: '0.88rem' }}
            >
                Add
            </button>
        </div>
    );
}

/**
 * Admin configs (workstream I): one focused page per group, reached via
 * the pill sub-navigation — Bot & Messages, Telegram Gate, About & Home,
 * Links, Work Methods, Payment Methods, Reports. Each page carries only
 * its own settings.
 */
export default function AdminConfigs(props: Props) {
    const page = usePage();
    const flash = page.flash as { status?: string } | undefined;
    const [startText, setStartText] = useState(props.start_message?.message_text ?? '');
    const [startButton, setStartButton] = useState(props.start_message?.button_text ?? '');
    const [botLink, setBotLink] = useState(props.required_config?.bot_link ?? '');
    const [about, setAbout] = useState(props.about_config ?? { title: '', content: '', icon_class: '' });
    const [report, setReport] = useState({
        session_id: '',
        target_date: '',
        ok_list_file_name: '',
        total_ok_usernames: '',
    });
    const group = props.group;

    return (
        <AdminLayout current="/admin/configs/">
            <Head title="Admin · Configs" />
            <div className="mx-auto max-w-[860px] py-8">
                <h1 className="adm-title">
                    Admin · <span>Configs</span>
                </h1>
                {flash?.status && <div className="adm-success">{flash.status}</div>}

                <nav className="admin-configs-nav" aria-label="Config groups">
                    {GROUPS.map((g) => (
                        <Link
                            key={g.key}
                            href={`/admin/configs/${g.key}/`}
                            className={`admin-configs-pill${group === g.key ? ' is-active' : ''}`}
                        >
                            <i className={g.icon} /> {g.label}
                        </Link>
                    ))}
                </nav>

                {group === 'bot' && props.start_message && (
                    <Section
                        title="Bot Start Message"
                        desc="The welcome message and button a user sees when they start the bot."
                    >
                        <textarea
                            value={startText}
                            onChange={(e) => setStartText(e.target.value)}
                            rows={4}
                            className="adm-textarea"
                        />
                        <p className="adm-muted mt-1 text-xs">
                            Telegram styles: **bold**, _italic_, __underline__, ~~strike~~, ||spoiler||, `code`, and
                            [text](https://link) — the preview below shows how they will render.
                        </p>
                        {startText.trim() && (
                            <div
                                className="mt-3 rounded-[10px] px-4 py-3 text-sm"
                                style={{
                                    background: 'rgba(0,230,138,0.05)',
                                    border: '1px dashed rgba(0,230,138,0.35)',
                                    marginBottom: '0.75rem',
                                }}
                            >
                                <div
                                    className="mb-1 text-xs font-semibold tracking-wide"
                                    style={{ color: 'var(--muted)' }}
                                >
                                    PREVIEW
                                </div>
                                <div
                                    className="tg-text"
                                    style={{ whiteSpace: 'pre-wrap' }}
                                    dangerouslySetInnerHTML={{ __html: formatPreviewHtml(startText) }}
                                />
                            </div>
                        )}
                        <div className="flex gap-2" style={{ marginTop: '0.75rem' }}>
                            <input
                                value={startButton}
                                onChange={(e) => setStartButton(e.target.value)}
                                placeholder="Button text"
                                className="adm-input"
                                style={{ flex: 1 }}
                            />
                            <button
                                type="button"
                                onClick={() =>
                                    router.post('/admin/configs/start-message/', {
                                        message_text: startText,
                                        button_text: startButton,
                                    })
                                }
                                className="adm-btn adm-btn-accent"
                            >
                                Save
                            </button>
                        </div>
                    </Section>
                )}

                {group === 'gate' && props.required_config && (
                    <Section
                        title="Telegram Gate (Required Config)"
                        desc="The bot link shown on the 'Telegram required' page every visitor must open first."
                    >
                        <div className="flex gap-2">
                            <input
                                value={botLink}
                                onChange={(e) => setBotLink(e.target.value)}
                                placeholder="https://t.me/yourbot"
                                className="adm-input"
                                style={{ flex: 1 }}
                            />
                            <button
                                type="button"
                                onClick={() => router.post('/admin/configs/required/', { bot_link: botLink })}
                                className="adm-btn adm-btn-accent"
                            >
                                Save
                            </button>
                        </div>
                    </Section>
                )}

                {group === 'about' && props.about_config && (
                    <Section title="About Us" desc="Title, text and icon of the public About Us page.">
                        <input
                            value={about.title}
                            onChange={(e) => setAbout({ ...about, title: e.target.value })}
                            placeholder="Title"
                            className="adm-textarea"
                            style={{ marginBottom: '0.5rem' }}
                        />
                        <textarea
                            value={about.content}
                            onChange={(e) => setAbout({ ...about, content: e.target.value })}
                            rows={4}
                            placeholder="Content"
                            className="adm-textarea"
                            style={{ marginBottom: '0.5rem' }}
                        />
                        <div className="flex gap-2">
                            <input
                                value={about.icon_class}
                                onChange={(e) => setAbout({ ...about, icon_class: e.target.value })}
                                placeholder="Icon class (fas fa-info-circle)"
                                className="adm-input"
                                style={{ flex: 1 }}
                            />
                            <button
                                type="button"
                                onClick={() => router.post('/admin/configs/about/', about)}
                                className="adm-btn adm-btn-accent"
                            >
                                Save
                            </button>
                        </div>
                    </Section>
                )}

                {group === 'about' && props.home_buttons && (
                    <Section title="Home Buttons" desc="Buttons shown on the home page, in order.">
                        <RowList
                            rows={props.home_buttons}
                            describe={(r) =>
                                `${r.label} → ${r.url} (order ${r.order}${r.is_active ? '' : ', inactive'})`
                            }
                            deletePath={(id) => `/admin/configs/home-buttons/${id}/delete/`}
                        />
                        <AddRow
                            fields={[
                                ['f1', 'Label'],
                                ['f2', 'URL'],
                                ['f3', 'Order'],
                            ]}
                            submitPath="/admin/configs/home-buttons/"
                        />
                    </Section>
                )}

                {group === 'links' && props.apk_links && (
                    <Section title="APK Links" desc="Download links for the Android app, shown on the All Links page.">
                        <RowList
                            rows={props.apk_links}
                            describe={(r) => `${r.app_name} → ${r.apk_link}`}
                            deletePath={(id) => `/admin/configs/apks/${id}/delete/`}
                        />
                        <AddRow
                            fields={[
                                ['f1', 'App name'],
                                ['f2', 'APK link'],
                            ]}
                            submitPath="/admin/configs/apks/"
                        />
                    </Section>
                )}

                {group === 'links' && props.channel_links && (
                    <Section title="Channel Links" desc="Telegram channels listed on the All Links page.">
                        <RowList
                            rows={props.channel_links}
                            describe={(r) => `${r.channel_name} → ${r.link}`}
                            deletePath={(id) => `/admin/configs/channels/${id}/delete/`}
                        />
                        <AddRow
                            fields={[
                                ['f1', 'Channel name'],
                                ['f2', 'Link'],
                                ['f3', 'Icon class'],
                            ]}
                            submitPath="/admin/configs/channels/"
                        />
                    </Section>
                )}

                {group === 'links' && props.social_links && (
                    <Section title="Social Links" desc="Social profiles shown in the site footer.">
                        <RowList
                            rows={props.social_links}
                            describe={(r) => `${r.platform} → ${r.url} (order ${r.order})`}
                            deletePath={(id) => `/admin/configs/socials/${id}/delete/`}
                        />
                        <AddRow
                            fields={[
                                ['f1', 'Platform'],
                                ['f2', 'URL'],
                                ['f3', 'Icon class'],
                                ['f4', 'Order'],
                            ]}
                            submitPath="/admin/configs/socials/"
                        />
                    </Section>
                )}

                {group === 'methods' && props.work_methods && (
                    <Section title="Work Methods" desc="How-to-work videos listed on the All Links page.">
                        <RowList
                            rows={props.work_methods}
                            describe={(r) => `${r.title} → ${r.video_link}`}
                            deletePath={(id) => `/admin/configs/work-methods/${id}/delete/`}
                        />
                        <AddRow
                            fields={[
                                ['f1', 'Title'],
                                ['f2', 'Video link'],
                                ['f3', 'Thumbnail file id (optional)'],
                            ]}
                            submitPath="/admin/configs/work-methods/"
                        />
                    </Section>
                )}

                {group === 'payments' && props.global_methods && (
                    <Section
                        title="Global Payment Methods"
                        desc="Payment methods users can save their own account numbers for."
                    >
                        <RowList
                            rows={props.global_methods}
                            describe={(r) =>
                                `${r.name}${r.description ? ` — ${r.description}` : ''}${r.is_active ? '' : ' (inactive)'}`
                            }
                            deletePath={(id) => `/admin/configs/global-methods/${id}/delete/`}
                        />
                        <AddRow
                            fields={[
                                ['f1', 'Name'],
                                ['f2', 'Description'],
                            ]}
                            submitPath="/admin/configs/global-methods/"
                        />
                    </Section>
                )}

                {group === 'reports' && props.reports && props.sessions && (
                    <Section
                        title="Processed Reports"
                        desc="Marks an Instagram session's report as processed for a date."
                    >
                        <RowList
                            rows={props.reports}
                            describe={(r) =>
                                `${r.session_title} · ${r.target_date} · ${r.ok_list_file_name} · ${r.total_ok_usernames} OK`
                            }
                            deletePath={(id) => `/admin/configs/reports/${id}/delete/`}
                        />
                        <div className="mt-3 flex flex-wrap gap-2">
                            <select
                                value={report.session_id}
                                onChange={(e) => setReport({ ...report, session_id: e.target.value })}
                                className="adm-select"
                                style={{ width: 'auto', padding: '0.5rem 0.8rem', fontSize: '0.88rem' }}
                            >
                                <option value="">Session…</option>
                                {props.sessions.map((s) => (
                                    <option key={s.id} value={s.id}>
                                        {s.title}
                                    </option>
                                ))}
                            </select>
                            <input
                                type="date"
                                value={report.target_date}
                                onChange={(e) => setReport({ ...report, target_date: e.target.value })}
                                className="adm-input"
                                style={{ width: 'auto', padding: '0.5rem 0.8rem', fontSize: '0.88rem' }}
                            />
                            <input
                                value={report.ok_list_file_name}
                                onChange={(e) => setReport({ ...report, ok_list_file_name: e.target.value })}
                                placeholder="OK list file name"
                                className="adm-input"
                                style={{ flex: 1, padding: '0.5rem 0.8rem', fontSize: '0.88rem' }}
                            />
                            <input
                                value={report.total_ok_usernames}
                                onChange={(e) => setReport({ ...report, total_ok_usernames: e.target.value })}
                                placeholder="Total OK"
                                className="adm-input"
                                style={{ width: '6.5rem', padding: '0.5rem 0.8rem', fontSize: '0.88rem' }}
                            />
                            <button
                                type="button"
                                onClick={() => router.post('/admin/configs/reports/', report)}
                                className="adm-btn adm-btn-accent"
                                style={{ padding: '0.5rem 1rem', fontSize: '0.88rem' }}
                            >
                                Mark processed
                            </button>
                        </div>
                    </Section>
                )}
            </div>
        </AdminLayout>
    );
}
