import { useEffect } from 'react';

import Layout from '../components/Layout';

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
            };
        };
    }
}

/** Source `home/require_telegram.html` + the base template's Telegram guard:
 * inside the Telegram WebApp, post initData to tg-login and return home. */
export default function RequireTelegram({ bot_link }: Props) {
    useEffect(() => {
        const webApp = window.Telegram?.WebApp;
        if (!webApp?.initData) return;
        webApp.ready?.();
        webApp.expand?.();
        void fetch('/api/auth/tg-login/', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ init_data: webApp.initData, next: '/' }),
            credentials: 'same-origin',
        }).then((response) => {
            if (response.ok) window.location.replace('/');
        });
    }, []);

    return (
        <Layout>
            <div className="mx-auto max-w-xl py-14 text-center">
                <div className="glass-card px-8 py-10">
                    <i className="fab fa-telegram mb-5 text-5xl text-brand-500" />
                    <h1 className="font-display text-2xl font-extrabold">Telegram Required</h1>
                    <p className="mt-3 text-sm leading-relaxed text-[#6b7a99]">
                        MetaIncomeHub only works inside our Telegram Mini App. Open the bot below and tap{' '}
                        <strong className="text-[#e8ecf4]">/start</strong> to continue.
                    </p>
                    <p className="mt-8 mb-3 text-xs font-bold tracking-widest text-[#6b7a99] uppercase">
                        How to access
                    </p>
                    <ol className="space-y-2 text-left text-sm text-[#6b7a99]">
                        <li>
                            1. Open{' '}
                            <a
                                href={`${bot_link}?start=start`}
                                target="_blank"
                                rel="noopener noreferrer"
                                className="font-semibold text-brand-400"
                            >
                                our bot
                            </a>{' '}
                            — auto <strong className="text-[#e8ecf4]">/start</strong>
                        </li>
                        <li>2. Tap the MetaIncomeHub button in the bot to open the Mini App.</li>
                        <li>3. You will be signed in automatically — no password needed.</li>
                    </ol>
                    <a
                        href={`${bot_link}?start=start`}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="mt-8 inline-flex items-center gap-2 rounded-xl bg-brand-500 px-6 py-3 text-sm font-bold text-surface-900"
                    >
                        <i className="fab fa-telegram" /> Open in Telegram
                    </a>
                </div>
            </div>
        </Layout>
    );
}
