import { Head, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

/** Forgot password — request a reset code. The code is sent by the
 * bot to the admin's linked Telegram account; the response is always
 * the same generic message so accounts can't be enumerated. */
export default function AdminForgot() {
    const page = usePage();
    const flash = page.flash as { status?: string; error?: string } | undefined;
    const [username, setUsername] = useState('');
    const [processing, setProcessing] = useState(false);

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        router.post(
            '/admin/forgot/',
            { username },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
            },
        );
    };

    return (
        <div className="admin-login">
            <Head title="Admin · Forgot password — MetaIncomeHub" />
            <div className="adm-card admin-login-card">
                <h1 className="adm-title">
                    Admin · <span>Forgot password</span>
                </h1>
                <p className="adm-muted" style={{ marginBottom: '1.25rem' }}>
                    Enter your admin username or email. If the account has Telegram linked, the bot will send it a
                    6-digit reset code (valid for 10 minutes).
                </p>

                {flash?.status && <div className="adm-success">{flash.status}</div>}
                {flash?.error && <div className="adm-error">{flash.error}</div>}

                <form onSubmit={submit}>
                    <label className="adm-label" htmlFor="admin-forgot-username">
                        Username or email
                    </label>
                    <input
                        id="admin-forgot-username"
                        className="adm-input"
                        type="text"
                        autoComplete="username"
                        value={username}
                        onChange={(event) => setUsername(event.target.value)}
                        style={{ marginBottom: '1.5rem' }}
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

                <p className="adm-muted" style={{ marginTop: '1rem', textAlign: 'center' }}>
                    Already have a code? <a href="/admin/forgot/reset/">Enter it here</a> ·{' '}
                    <a href="/admin/login/">Back to login</a>
                </p>
            </div>
        </div>
    );
}
