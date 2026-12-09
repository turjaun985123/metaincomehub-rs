import { Head, Link } from '@inertiajs/react';

import Layout from '../components/Layout';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

interface ErrorCopy {
    title: string;
    desc: string;
    contactIcon: string;
    contactBefore: string;
    contactAfter: string;
}

/** Copy carried verbatim from the original error templates
 * (templates/400.html, 403.html, 404.html, 500.html — one shared design,
 * amber→red gradient code, contact box, Go Home / Contact Admin row). */
const COPY: Record<number, ErrorCopy> = {
    400: {
        title: 'Bad Request',
        desc: "The server couldn't understand your request. This might be due to a malformed URL or invalid data in your submission.",
        contactIcon: 'fa-solid fa-triangle-exclamation fa-sm',
        contactBefore: 'If this keeps happening, contact the admin on Telegram —',
        contactAfter: 'Include what you were doing so we can fix it quickly.',
    },
    403: {
        title: 'Access Denied',
        desc: "You don't have permission to access this page. If you believe this is a mistake, please reach out to the admin for assistance.",
        contactIcon: 'fa-solid fa-lock fa-sm',
        contactBefore: 'Think you should have access? Contact the admin on Telegram —',
        contactAfter: 'Include the page you were trying to reach.',
    },
    404: {
        title: 'Page Not Found',
        desc: "The page you're looking for doesn't exist or may have been moved somewhere else. Double-check the URL and try again.",
        contactIcon: 'fa-solid fa-triangle-exclamation fa-sm',
        contactBefore: 'If this keeps happening, contact the admin on Telegram —',
        contactAfter: 'Include what you were doing so we can fix it quickly.',
    },
    500: {
        title: 'Server Error',
        desc: "Something went wrong on our end. We're working to fix it — please try again in a few minutes.",
        contactIcon: 'fa-solid fa-triangle-exclamation fa-sm',
        contactBefore: 'If this keeps happening, contact the admin on Telegram —',
        contactAfter: 'Include what you were doing so we can fix it quickly.',
    },
};

export default function Error({ error }: Props) {
    const copy = COPY[error.status];
    const title = copy?.title ?? 'Error';
    const desc = copy?.desc ?? error.message;

    return (
        <Layout>
            <Head title={`${error.status} — ${title} · MetaIncomeHub`} />
            <div className="error-wrapper">
                <div className="error-card">
                    <Link
                        href="/"
                        style={{
                            display: 'inline-flex',
                            alignItems: 'center',
                            gap: '4px',
                            textDecoration: 'none',
                            marginBottom: '28px',
                        }}
                    >
                        <span className="logo-text font-display text-lg font-extrabold">MetaIncomeHub</span>
                        <span className="logo-dot" aria-hidden="true" />
                    </Link>

                    <div className="error-code">{error.status}</div>
                    <div className="error-title">{title}</div>
                    <div className="error-divider" />
                    <p className="error-desc">{desc}</p>

                    {copy && (
                        <div className="contact-box">
                            <i className={copy.contactIcon} />
                            <p>
                                {copy.contactBefore}{' '}
                                <a href="https://t.me/MetaIncomeHub" target="_blank" rel="noopener noreferrer">
                                    @MetaIncomeHub
                                </a>
                                . {copy.contactAfter}
                            </p>
                        </div>
                    )}

                    <div className="btn-row">
                        <Link href="/" className="btn-error-primary">
                            <i className="fa-solid fa-house fa-xs" /> Go Home
                        </Link>
                        <a
                            href="https://t.me/MetaIncomeHub"
                            target="_blank"
                            rel="noopener noreferrer"
                            className="btn-error-secondary"
                        >
                            <i className="fab fa-telegram fa-xs" /> Contact Admin
                        </a>
                    </div>
                </div>
            </div>
        </Layout>
    );
}
