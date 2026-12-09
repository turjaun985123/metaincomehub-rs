import { Head } from '@inertiajs/react';
import { useEffect, useState } from 'react';

interface Props {
    bot_link: string;
}

declare global {
    interface Window {
        Telegram?: {
            WebApp?: {
                initData?: string;
                ready?: () => void;
                expand?: () => void;
                setHeaderColor?: (color: string) => void;
                setBackgroundColor?: (color: string) => void;
            };
        };
    }
}

/** Source `home/require_telegram.html` — a standalone page (no site
 * chrome): inside the Telegram WebApp it shows the verifying loader and
 * posts initData to tg-login; outside, it shows the access guide card.
 * The RS port keeps its JSON tg-login wiring (the original used a form
 * POST to the same endpoint). */
export default function RequireTelegram({ bot_link }: Props) {
    const [insideTelegram, setInsideTelegram] = useState(false);
    const [error, setError] = useState('');

    useEffect(() => {
        const webApp = window.Telegram?.WebApp;
        if (!webApp?.initData) return;
        setInsideTelegram(true);
        webApp.ready?.();
        webApp.expand?.();
        webApp.setHeaderColor?.('#0a0e17');
        webApp.setBackgroundColor?.('#0a0e17');
        const next = new URLSearchParams(window.location.search).get('next') || '/';
        void fetch('/api/auth/tg-login/', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ init_data: webApp.initData, next }),
            credentials: 'same-origin',
        })
            .then((response) => {
                if (response.ok) {
                    window.location.replace(next);
                } else {
                    setError('Verification failed. Please close and reopen the Mini App.');
                }
            })
            .catch(() => setError('Verification failed. Please check your connection and try again.'));
    }, []);

    return (
        <div className="req-page">
            <Head title="Telegram Required — MetaIncomeHub" />
            <div className="page">
                <div className={`loader${insideTelegram ? ' is-active' : ''}`}>
                    <div className="spinner" />
                    <div className="loader-text">Verifying your identity...</div>
                </div>

                <div className={`error-msg${error ? ' is-active' : ''}`}>{error}</div>

                <div className={`card-wrap${insideTelegram ? '' : ' is-active'}`}>
                    <div className="card">
                        <div className="icon-circle">
                            <i className="fab fa-telegram" />
                        </div>
                        <h1 className="title">Telegram Required</h1>
                        <p className="desc">
                            This site works exclusively inside <strong>Telegram</strong>. Browser access is not
                            supported — you must open it through the Telegram Mini App.
                        </p>

                        <div className="steps">
                            <p className="steps-label">How to access</p>
                            <ol>
                                <li>Open Telegram on any device</li>
                                <li>
                                    Open{' '}
                                    <a href={`${bot_link}?start=start`} target="_blank" rel="noopener noreferrer">
                                        our bot
                                    </a>{' '}
                                    — auto <strong>/start</strong>
                                </li>
                                <li>
                                    Launch <strong>MetaIncomeHub</strong>
                                </li>
                            </ol>
                        </div>
                    </div>
                </div>

                {!insideTelegram && <div className="page-footer">MetaIncomeHub · Telegram Mini App</div>}
            </div>
        </div>
    );
}
