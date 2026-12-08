import Layout from '../../components/Layout';

interface Props {
    title: string;
    content: string;
    icon_class: string;
}

export default function AboutUs({ title, content, icon_class }: Props) {
    return (
        <Layout>
            <div className="mx-auto max-w-[680px] py-12 text-center">
                <div
                    className="mx-auto mb-5 flex items-center justify-center rounded-[20px] text-3xl"
                    style={{ width: 64, height: 64, background: 'var(--accent-dim)', color: 'var(--accent)' }}
                >
                    <i className={icon_class || 'fas fa-info-circle'} />
                </div>
                <h1 className="mb-4 font-display text-2xl font-extrabold">{title || 'About Us'}</h1>
                <div
                    className="rounded-2xl p-6 text-left text-sm leading-relaxed"
                    style={{ background: 'var(--card)', border: '1px solid var(--border)', whiteSpace: 'pre-wrap' }}
                >
                    {content}
                </div>
            </div>
        </Layout>
    );
}
