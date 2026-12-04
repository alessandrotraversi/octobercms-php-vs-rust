<?php namespace OctoberRs\Demo\Components;

use Cms\Classes\ComponentBase;
use OctoberRs\Demo\Classes\DemoData;

/**
 * blogPost: one post by slug; an empty or unknown slug renders the theme's 404 page (F07).
 */
class BlogPost extends ComponentBase
{
    /** @var array|null Read by the default markup as __SELF__.post. */
    public $post;

    public function componentDetails()
    {
        return ['name' => 'Blog post', 'description' => 'One demo post, found by its slug.'];
    }

    public function defineProperties()
    {
        return [
            'slug' => ['title' => 'Slug', 'type' => 'string', 'default' => ''],
        ];
    }

    public function onRun()
    {
        $slug = (string) $this->property('slug');
        $row = $slug === '' ? null : DemoData::findPost($slug);
        if (!$row) {
            $this->setStatusCode(404);
            return $this->controller->run('404');
        }

        $this->post = [
            'id' => (int) $row->id,
            'title' => $row->title,
            'slug' => $row->slug,
            'excerpt' => $row->excerpt,
            'content_html' => $row->content_html,
            'published_at' => DemoData::sqlTime($row->published_at),
        ];
        $this->page['post'] = $this->post;
    }
}
