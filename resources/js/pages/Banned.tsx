import Layout from '../components/Layout';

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

/** Source `home/banned.html`. */
export default function Banned({ profile }: Props) {
    return (
        <Layout>
            <div className="mx-auto max-w-xl py-14 text-center">
                <div className="glass-card px-8 py-10">
                    <i className="fas fa-ban mb-5 text-5xl text-red-400" />
                    <h1 className="font-display text-2xl font-extrabold">Account Restricted</h1>
                    <p className="mt-3 text-sm leading-relaxed text-[#6b7a99]">
                        Your account has been restricted from using MetaIncomeHub.
                    </p>
                    {profile ? (
                        <div className="mt-6 space-y-3 text-left">
                            <div>
                                <p className="text-xs font-bold tracking-widest text-[#6b7a99] uppercase">
                                    Reason
                                </p>
                                <p className="mt-1 text-sm">
                                    {profile.ban_reason || 'No reason provided.'}
                                </p>
                            </div>
                            {profile.banned_until ? (
                                <p className="text-xs text-[#6b7a99]">
                                    Suspension ends: {profile.banned_until}
                                </p>
                            ) : (
                                <p className="text-xs text-[#6b7a99]">
                                    This restriction is permanent. Contact support if you believe
                                    this is a mistake.
                                </p>
                            )}
                        </div>
                    ) : null}
                </div>
            </div>
        </Layout>
    );
}
