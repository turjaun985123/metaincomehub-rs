import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

/** Forgotten password — the user's design (2026-12-09). This page is
 * deliberately NOT linked from the login page: admins save this URL
 * ahead of time (Dashboard → Security card) together with the
 * recovery Telegram ID stored on their account. Step 1 sends a
 * 6-digit code via the bot to that saved ID; step 2 sets the new
 * password. Responses are always generic — no account enumeration. */
export default function AdminForgottenPassword() {
    const page = usePage();
    const flash = page.flash as { status?: string; error?: string } | undefined;
    const [username, setUsername] = useState('');
    const [code, setCode] = useState('');
    const [password, setPassword] = useState('');
    const [confirmation, setConfirmation] = useState('');
    const [processing, setProcessing] = useState(false);

    const requestCode = (event: React.FormEvent) => {
        event.preventDefault();
        router.post(
            '/admin/forgottenpassword',
            { username },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
            },
        );
    };

    const resetPassword = (event: React.FormEvent) => {
        event.preventDefault();
        router.post(
            '/admin/forgottenpassword/reset/',
            { username, code, password, password_confirmation: confirmation },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
            },
        );
    };

    return (
        <div className="admin-login">
            <Head title="Admin · Forgotten password — MetaIncomeHub" />
            <div className="adm-card admin-login-card">
                <h1 className="adm-title">
                    Admin · <span>Forgotten password</span>
                </h1>
                <p className="adm-muted" style={{ marginBottom: '1.25rem' }}>
                    Enter your admin username or user ID. If the account has a recovery Telegram ID saved, the bot will
                    send a 6-digit reset code to it (valid for 10 minutes).
                </p>

                {flash?.status && <div className="adm-success">{flash.status}</div>}
                {flash?.error && <div className="adm-error">{flash.error}</div>}

                <form onSubmit={requestCode}>
                    <label className="adm-label" htmlFor="forgotten-username">
                        Username or user ID
                    </label>
                    <input
                        id="forgotten-username"
                        className="adm-input"
                        type="text"
                        autoComplete="username"
                        value={username}
                        onChange={(event) => setUsername(event.target.value)}
                        style={{ marginBottom: '1rem' }}
                    />
                    <button
                        type="submit"
                        className="adm-btn adm-btn-accent"
                        disabled={processing}
                        style={{ width: '100%' }}
                    >
                        Send reset code
                    </button>
                </form>

                <hr style={{ border: 'none', borderTop: '1px solid rgba(255,255,255,0.08)', margin: '1.5rem 0' }} />

                <form onSubmit={resetPassword}>
                    <label className="adm-label" htmlFor="forgotten-code">
                        Reset code
                    </label>
                    <input
                        id="forgotten-code"
                        className="adm-input"
                        type="text"
                        inputMode="numeric"
                        autoComplete="one-time-code"
                        value={code}
                        onChange={(event) => setCode(event.target.value)}
                        style={{ marginBottom: '1rem' }}
                    />

                    <label className="adm-label" htmlFor="forgotten-password">
                        New password
                    </label>
                    <input
                        id="forgotten-password"
                        className="adm-input"
                        type="password"
                        autoComplete="new-password"
                        value={password}
                        onChange={(event) => setPassword(event.target.value)}
                        style={{ marginBottom: '1rem' }}
                    />

                    <label className="adm-label" htmlFor="forgotten-confirmation">
                        Confirm new password
                    </label>
                    <input
                        id="forgotten-confirmation"
                        className="adm-input"
                        type="password"
                        autoComplete="new-password"
                        value={confirmation}
                        onChange={(event) => setConfirmation(event.target.value)}
                        style={{ marginBottom: '1.5rem' }}
                    />

                    <button
                        type="submit"
                        className="adm-btn adm-btn-accent"
                        disabled={processing}
                        style={{ width: '100%' }}
                    >
                        Set new password
                    </button>
                </form>
            </div>
        </div>
    );
}
