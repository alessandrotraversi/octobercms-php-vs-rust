<?php namespace OctoberRs\Demo\Components;

use Cms\Classes\ComponentBase;
use OctoberRs\Demo\Classes\DemoData;
use SystemException;

/**
 * blogPosts: a page of posts with pagination. Same properties and values as October RS (F07).
 */
class BlogPosts extends ComponentBase
{
    /** @var array Posts on the current page, read by the default markup as __SELF__.posts. */
    public $posts = [];

    /** @var array Read by the default markup as __SELF__.pagination. */
    public $pagination = [];

    public function componentDetails()
    {
        return ['name' => 'Blog posts', 'description' => 'A paginated list of demo posts.'];
    }

    public function defineProperties()
    {
        return [
            'postsPerPage' => ['title' => 'Posts per page', 'type' => 'string', 'default' => '10'],
            'pageNumber' => ['title' => 'Page number', 'type' => 'string', 'default' => '1'],
            'sortOrder' => [
                'title' => 'Sort order',
                'type' => 'dropdown',
                'default' => 'published_at desc',
                'options' => ['published_at desc' => 'Newest first', 'published_at asc' => 'Oldest first'],
            ],
            'postPage' => ['title' => 'Post page', 'type' => 'string', 'default' => 'blog/post'],
        ];
    }

    public function onRun()
    {
        $perPage = $this->integer('postsPerPage', 10);
        if ($perPage < 1 || $perPage > 50) {
            throw new SystemException('blogPosts: postsPerPage must be between 1 and 50.');
        }
        $current = max(1, $this->integer('pageNumber', 1));
        $ascending = $this->property('sortOrder') === 'published_at asc';
        $postPage = (string) ($this->property('postPage') ?: 'blog/post');

        [$rows, $total] = DemoData::listPosts(($current - 1) * $perPage, $perPage, $ascending);
        $last = max(1, (int) ceil($total / $perPage));

        $this->posts = array_map(function ($row) use ($postPage) {
            return [
                'id' => (int) $row->id,
                'title' => $row->title,
                'slug' => $row->slug,
                'excerpt' => $row->excerpt,
                'published_at' => DemoData::sqlTime($row->published_at),
                'url' => $this->controller->pageUrl($postPage, ['slug' => $row->slug], false),
            ];
        }, $rows);

        $this->pagination = [
            'current' => $current,
            'last' => $last,
            'per_page' => $perPage,
            'total' => $total,
            'previous_url' => $current > 1 ? $this->listUrl(min($current - 1, $last)) : null,
            'next_url' => $current < $last ? $this->listUrl($current + 1) : null,
        ];

        $this->page['posts'] = $this->posts;
        $this->page['pagination'] = $this->pagination;
    }

    /**
     * Integer property; a value that is not a whole number falls back to $default, as in October RS.
     */
    protected function integer(string $name, int $default): int
    {
        $value = trim((string) $this->property($name, $default));
        return ctype_digit($value) ? (int) $value : $default;
    }

    /**
     * URL of list page $n, or null when pageNumber is not bound to a URL parameter.
     * Page 1 leaves the parameter out.
     */
    protected function listUrl(int $n): ?string
    {
        $param = $this->paramName('pageNumber');
        if (!$param) {
            return null;
        }
        $page = $this->controller->getPage();
        return $this->controller->pageUrl($page->getBaseFileName(), [$param => $n > 1 ? $n : null], false);
    }
}
