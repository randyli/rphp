<?php
#[Route]
#[Cache]
class UserController {
    #[Inject]
    public $repository;

    #[Middleware]
    public function show($id) {
        echo $id;
    }
}

$user = new UserController();
$user->show("hello");
echo "done";
