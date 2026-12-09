import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import AdminNav from '../../components/AdminNav';
import Layout from '../../components/Layout';

interface Row {
    id: number;
    [key: string]: string | number | boolean | null;
}

interface Props {
    start_message: { message_text: string; button_text: string };
    required_config: { bot_link: string };
    about_config: { title: string; content: string; icon_class: string };
    home_buttons: Row[];
    global_methods: Row[];
    apk_links: Row[];
    work_methods: Row[];
    channel_links: Row[];
    social_links: Row[];
    reports: Row[];
    sessions: Array<{ id: number; title: string }>;
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
    return (
        <section className="adm-card" style={{ marginBottom: '1.5rem' }}>
            <h2 className="mb-4 font-display text-lg font-bold">{title}</h2>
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

/** Admin configs: singletons + simple CRUD lists + processed reports. */
export default function AdminConfigs(props: Props) {
    const page = usePage();
    const flash = page.flash as { status?: string } | undefined;
    const [startText, setStartText] = useState(props.start_message.message_text);
    const [startButton, setStartButton] = useState(props.start_message.button_text);
    const [botLink, setBotLink] = useState(props.required_config.bot_link);
    const [about, setAbout] = useState(props.about_config);
    const [report, setReport] = useState({
        session_id: '',
        target_date: '',
        ok_list_file_name: '',
        total_ok_usernames: '',
    });

    return (
        <Layout>
            <Head title="Admin · Configs" />
            <div className="mx-auto max-w-[760px] py-8">
                <h1 className="adm-title">
                    Admin · <span>Configs</span>
                </h1>
                <AdminNav current="/admin/configs/" />
                {flash?.status && <div className="adm-success">{flash.status}</div>}

                <Section title="Bot Start Message">
                    <textarea
                        value={startText}
                        onChange={(e) => setStartText(e.target.value)}
                        rows={4}
                        className="adm-textarea"
                        style={{ marginBottom: '0.75rem' }}
                    />
                    <div className="flex gap-2">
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

                <Section title="Telegram Gate (Required Config)">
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

                <Section title="About Us">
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

                <Section title="Home Buttons">
                    <RowList
                        rows={props.home_buttons}
                        describe={(r) => `${r.label} → ${r.url} (order ${r.order}${r.is_active ? '' : ', inactive'})`}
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

                <Section title="Global Payment Methods">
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

                <Section title="APK Links">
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

                <Section title="Work Methods">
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

                <Section title="Channel Links">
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

                <Section title="Social Links">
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

                <Section title="Processed Reports">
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
            </div>
        </Layout>
    );
}
