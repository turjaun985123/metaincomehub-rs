import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

/** Web admin login (source: Django admin's username/password login).
 * Accepts the same credentials as the bot `/admin` command. Standalone
 * page in the site's design language — no site chrome, like the
 * Telegram-required page. */
export default function AdminLogin() {
    const page = usePage();
    const flash = page.flash as { error?: string } | undefined;
    const [username, setUsername] = useState('');
    const [password, setPassword] = useState('');
    const [processing, setProcessing] = useState(false);

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        router.post(
            '/admin/login/',
            { username, password },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
            },
        );
    };

    return (
        <div className="admin-login">
            <Head title="Admin · Login — MetaIncomeHub" />
            <div className="adm-card admin-login-card">
                <h1 className="adm-title">
                    Admin · <span>Login</span>
                </h1>
                <p className="adm-muted" style={{ marginBottom: '1.25rem' }}>
                    Sign in with your admin username and password — the same credentials as the bot <code>/admin</code>{' '}
                    command.
                </p>

                {flash?.error && <div className="adm-error">{flash.error}</div>}

                <form onSubmit={submit}>
                    <label className="adm-label" htmlFor="admin-username">
                        Username
                    </label>
                    <input
                        id="admin-username"
                        className="adm-input"
                        type="text"
                        autoComplete="username"
                        value={username}
                        onChange={(event) => setUsername(event.target.value)}
                        style={{ marginBottom: '1rem' }}
                    />

                    <label className="adm-label" htmlFor="admin-password">
                        Password
                    </label>
                    <input
                        id="admin-password"
                        className="adm-input"
                        type="password"
                        autoComplete="current-password"
                        value={password}
                        onChange={(event) => setPassword(event.target.value)}
                        style={{ marginBottom: '1.5rem' }}
                    />

                    <button
                        type="submit"
                        className="adm-btn adm-btn-accent"
                        disabled={processing}
                        style={{ width: '100%' }}
                    >
                        Log in
                    </button>
                </form>

                <p className="adm-muted" style={{ marginTop: '1rem', textAlign: 'center' }}>
                    <a href="/admin/forgot/">Forgot password?</a>
                </p>
            </div>
        </div>
    );
}
