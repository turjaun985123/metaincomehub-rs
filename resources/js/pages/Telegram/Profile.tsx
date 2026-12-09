import { Head, Link } from '@inertiajs/react';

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

/** Source `telegram_auth/profile.html` — markup and classes are the
 * template's own (see resources/css/app.css). */
export default function Profile({ profile, orders_count, submissions_count }: Props) {
    return (
        <Layout>
            <Head title="Profile | MetaIncomeHub" />
            <div className="profile-wrap">
                <div className="profile-card">
                    <div className="profile-avatar">{profile.first_name ? profile.first_name.charAt(0) : '?'}</div>
                    <div className="profile-name">
                        {profile.first_name}
                        {profile.last_name ? ` ${profile.last_name}` : ''}
                    </div>
                    {profile.username ? <div className="profile-username">@{profile.username}</div> : null}
                    <div className="profile-id">Telegram ID: {profile.telegram_id}</div>
                    {profile.is_premium ? (
                        <div className="profile-badge">
                            <i className="fas fa-star" /> Premium
                        </div>
                    ) : null}

                    <div className="stats-row">
                        <div className="stat-card">
                            <div className="stat-value">{orders_count}</div>
                            <div className="stat-label">Coin Orders</div>
                        </div>
                        <div className="stat-card">
                            <div className="stat-value">{submissions_count}</div>
                            <div className="stat-label">Submissions</div>
                        </div>
                    </div>

                    <div style={{ textAlign: 'left', marginTop: '1.5rem' }}>
                        <div className="detail-row">
                            <span className="detail-label">Language</span>
                            <span className="detail-value">{profile.language_code || '—'}</span>
                        </div>
                        <div className="detail-row">
                            <span className="detail-label">Joined</span>
                            <span className="detail-value">{profile.created_at}</span>
                        </div>
                    </div>

                    <Link href="/payments/settings/" className="history-link">
                        <i className="fas fa-gear" /> Payment Settings <i className="fas fa-arrow-right text-xs" />
                    </Link>
                    <Link href="/api/auth/history/" className="history-link">
                        View Activity History <i className="fas fa-arrow-right text-xs" />
                    </Link>
                </div>
            </div>
        </Layout>
    );
}
