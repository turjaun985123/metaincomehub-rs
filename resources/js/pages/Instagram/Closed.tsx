import Layout from '../../components/Layout';

interface Props {
    session: { id: number; title: string; description: string };
}

/** Instagram work — session closed page (source closed.html). */
export default function InstagramClosed({ session }: Props) {
    return (
        <Layout>
            <div className="mx-auto max-w-[560px] py-16 text-center">
                <div
                    className="mx-auto mb-5 flex items-center justify-center rounded-[20px] text-3xl"
                    style={{ width: 64, height: 64, background: 'rgba(251,191,36,0.12)', color: '#fbbf24' }}
                >
                    <i className="fas fa-lock" />
                </div>
                <h1 className="mb-2 font-display text-2xl font-extrabold">{session.title}</h1>
                <p className="text-sm" style={{ color: 'var(--muted)' }}>
                    This session is currently closed. Please check back during the next submission window.
                </p>
            </div>
        </Layout>
    );
}
