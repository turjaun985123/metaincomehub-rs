import { Head } from '@inertiajs/react';

interface TelegramProfile {
    telegram_id: number;
    username: string;
    first_name: string;
    is_banned: boolean;
    ban_reason: string;
    banned_until: string | null;
}

interface Props {
    profile: TelegramProfile | null;
}

/** Source `home/banned.html` — standalone page (no site chrome). */
export default function Banned({ profile }: Props) {
    return (
        <div className="banned-page">
            <Head title="Account Restricted — MetaIncomeHub" />
            <div className="page">
                <div className="card">
                    <div className="icon-circle">
                        <i className="fas fa-ban" />
                    </div>
                    <h1 className="title">Account Restricted</h1>
                    <p className="desc">
                        Your account has been restricted and you cannot access MetaIncomeHub at this time.
                    </p>

                    {profile?.is_banned && (
                        <div className="info-box">
                            <p className="info-label">Reason</p>
                            <p className="info-val">{profile.ban_reason || 'No reason provided.'}</p>
                            <p className="info-muted" style={{ marginTop: '0.75rem' }}>
                                {profile.banned_until ? (
                                    <>
                                        <i className="far fa-clock" /> Until {profile.banned_until}
                                    </>
                                ) : (
                                    <>
                                        <i className="fas fa-lock" /> Permanent
                                    </>
                                )}
                            </p>
                        </div>
                    )}

                    <p className="desc" style={{ marginBottom: 0 }}>
                        If you believe this is a mistake, please contact support.
                    </p>
                </div>

                <div className="page-footer">MetaIncomeHub · Telegram Mini App</div>
            </div>
        </div>
    );
}
