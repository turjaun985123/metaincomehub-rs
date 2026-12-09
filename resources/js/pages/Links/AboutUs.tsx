import { Head } from '@inertiajs/react';
import { Fragment } from 'react';

import Layout from '../../components/Layout';

interface Props {
    title: string;
    content: string;
    icon_class: string;
}

/** Source alllinks/about_us.html — the original renders the stored text
 * through Django's `linebreaks` filter (blank line → new paragraph,
 * single newline → <br>); mirrored here without injecting raw HTML. */
export default function AboutUs({ title, content, icon_class }: Props) {
    const paragraphs = (content || '').split(/\n\s*\n/);
    return (
        <Layout>
            <Head title={`${title || 'About Us'} — MetaIncomeHub`} />
            <div className="page-wrap">
                <div className="page-header">
                    <div className="page-icon">
                        <i className={icon_class || 'fas fa-info-circle'} />
                    </div>
                    <h1 className="page-title">{title || 'About Us'}</h1>
                </div>
                <div className="page-content">
                    {paragraphs.map((paragraph, i) => (
                        <p key={i}>
                            {paragraph.split('\n').map((line, j, lines) => (
                                <Fragment key={j}>
                                    {line}
                                    {j < lines.length - 1 && <br />}
                                </Fragment>
                            ))}
                        </p>
                    ))}
                </div>
            </div>
        </Layout>
    );
}
