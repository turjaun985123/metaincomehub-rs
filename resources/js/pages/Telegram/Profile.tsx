import { Link } from '@inertiajs/react';

import Layout from '../../components/Layout';

interface TelegramProfile {
    telegram_id: number;
    username: string;
    first_name: string;
    last_name: string;
    language_code: string;
    is_premium: boolean;
    created_at: string;
}

interface Props {
    profile: TelegramProfile;
    orders_count: number;
    submissions_count: number;
}

/** Source `telegram_auth/profile.html`. */
export default function Profile({ profile, orders_count, submissions_count }: Props) {
    return (
        <Layout>
            <div className="mx-auto max-w-[600px] py-8">
                <div className="glass-card px-8 py-10 text-center">
                    <div
                        className="mx-auto mb-5 flex h-20 w-20 items-center justify-center rounded-full font-display text-3xl font-extrabold text-surface-900"
                        style={{ background: 'var(--accent)', boxShadow: '0 0 30px var(--glow)' }}
                    >
                        {profile.first_name ? profile.first_name.charAt(0) : '?'}
                    </div>
                    <div className="font-display text-2xl font-extrabold">
                        {profile.first_name}
                        {profile.last_name ? ` ${profile.last_name}` : ''}
                    </div>
                    {profile.username ? (
                        <div className="mt-1 text-brand-400">@{profile.username}</div>
                    ) : null}
                    <div className="mt-2 text-xs text-[#6b7a99]">
                        Telegram ID: {profile.telegram_id}
                    </div>
                    {profile.is_premium ? (
                        <div
                            className="mt-3 inline-block rounded-full px-3 py-0.5 text-[0.7rem] font-bold tracking-wide text-brand-400 uppercase"
                            style={{ background: 'var(--accent-dim)' }}
                        >
                            <i className="fas fa-star mr-1" /> Premium
                        </div>
                    ) : null}

                    <div className="mt-8 grid grid-cols-2 gap-4">
                        <div className="rounded-[14px] border border-[rgba(107,122,153,0.15)] bg-surface-700 p-5">
                            <div className="font-display text-3xl font-extrabold text-brand-500">
                                {orders_count}
                            </div>
                            <div className="mt-1 text-xs tracking-wide text-[#6b7a99] uppercase">
                                Coin Orders
                            </div>
                        </div>
                        <div className="rounded-[14px] border border-[rgba(107,122,153,0.15)] bg-surface-700 p-5">
                            <div className="font-display text-3xl font-extrabold text-brand-500">
                                {submissions_count}
                            </div>
                            <div className="mt-1 text-xs tracking-wide text-[#6b7a99] uppercase">
                                Submissions
                            </div>
                        </div>
                    </div>

                    <div className="mt-6 text-left">
                        <div className="flex items-center justify-between border-b border-[rgba(107,122,153,0.15)] py-3">
                            <span className="text-sm text-[#6b7a99]">Language</span>
                            <span className="text-sm font-semibold">
                                {profile.language_code || '—'}
                            </span>
                        </div>
                        <div className="flex items-center justify-between py-3">
                            <span className="text-sm text-[#6b7a99]">Joined</span>
                            <span className="text-sm font-semibold">{profile.created_at}</span>
                        </div>
                    </div>

                    <Link
                        href="/api/auth/history/"
                        className="mt-6 inline-flex items-center gap-2 font-semibold text-brand-400"
                    >
                        View history <i className="fas fa-arrow-right text-xs" />
                    </Link>
                </div>
            </div>
        </Layout>
    );
}
