import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

/** Forgot password — set a new password with the 6-digit code the
 * bot sent to the admin's Telegram. Codes are single-use, expire in
 * 10 minutes, and allow at most 5 attempts. */
export default function AdminForgotReset() {
    const page = usePage();
    const flash = page.flash as { status?: string; error?: string } | undefined;
    const [username, setUsername] = useState('');
    const [code, setCode] = useState('');
    const [password, setPassword] = useState('');
    const [confirmation, setConfirmation] = useState('');
    const [processing, setProcessing] = useState(false);

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        router.post(
            '/admin/forgot/reset/',
            { username, code, password, password_confirmation: confirmation },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
            },
        );
    };

    return (
        <div className="admin-login">
            <Head title="Admin · Reset password — MetaIncomeHub" />
            <div className="adm-card admin-login-card">
                <h1 className="adm-title">
                    Admin · <span>Reset password</span>
                </h1>
                <p className="adm-muted" style={{ marginBottom: '1.25rem' }}>
                    Enter the 6-digit code from Telegram and choose a new password.
                </p>

                {flash?.status && <div className="adm-success">{flash.status}</div>}
                {flash?.error && <div className="adm-error">{flash.error}</div>}

                <form onSubmit={submit}>
                    <label className="adm-label" htmlFor="admin-reset-username">
                        Username or email
                    </label>
                    <input
                        id="admin-reset-username"
                        className="adm-input"
                        type="text"
                        autoComplete="username"
                        value={username}
                        onChange={(event) => setUsername(event.target.value)}
                        style={{ marginBottom: '1rem' }}
                    />

                    <label className="adm-label" htmlFor="admin-reset-code">
                        Reset code
                    </label>
                    <input
                        id="admin-reset-code"
                        className="adm-input"
                        type="text"
                        inputMode="numeric"
                        autoComplete="one-time-code"
                        value={code}
                        onChange={(event) => setCode(event.target.value)}
                        style={{ marginBottom: '1rem' }}
                    />

                    <label className="adm-label" htmlFor="admin-reset-password">
                        New password
                    </label>
                    <input
                        id="admin-reset-password"
                        className="adm-input"
                        type="password"
                        autoComplete="new-password"
                        value={password}
                        onChange={(event) => setPassword(event.target.value)}
                        style={{ marginBottom: '1rem' }}
                    />

                    <label className="adm-label" htmlFor="admin-reset-confirmation">
                        Confirm new password
                    </label>
                    <input
                        id="admin-reset-confirmation"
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

                <p className="adm-muted" style={{ marginTop: '1rem', textAlign: 'center' }}>
                    <a href="/admin/forgot/">Request a new code</a> · <a href="/admin/login/">Back to login</a>
                </p>
            </div>
        </div>
    );
}
