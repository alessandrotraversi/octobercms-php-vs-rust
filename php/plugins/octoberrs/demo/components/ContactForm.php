<?php namespace OctoberRs\Demo\Components;

use ApplicationException;
use Cms\Classes\ComponentBase;
use Flash;
use OctoberRs\Demo\Classes\DemoData;
use ValidationException;
use Validator;

/**
 * contactForm: validates and stores a message through its onSubmit AJAX handler (F08).
 */
class ContactForm extends ComponentBase
{
    const SENT = 'Thanks, your message was sent.';
    const NOT_SENT = 'Your message could not be sent. Please try again.';

    public function componentDetails()
    {
        return ['name' => 'Contact form', 'description' => 'Stores a message in demo_messages.'];
    }

    public function defineProperties()
    {
        return [];
    }

    public function onSubmit()
    {
        $data = [
            'name' => trim((string) post('name')),
            'email' => trim((string) post('email')),
            'message' => trim((string) post('message')),
        ];

        $validation = Validator::make($data, [
            'name' => 'required|max:100',
            'email' => 'required|max:254|email',
            'message' => 'required|max:2000',
        ]);
        if ($validation->fails()) {
            throw new ValidationException($validation);
        }

        try {
            DemoData::storeMessage($data['name'], $data['email'], $data['message']);
        }
        catch (\Throwable $error) {
            throw new ApplicationException(self::NOT_SENT);
        }

        $this->page['name'] = $data['name'];
        Flash::success(self::SENT);
    }
}
