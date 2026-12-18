module Physics
  implicit none
  type :: State
    real :: u
  contains
    procedure :: Advance => state_advance
    procedure :: Reset
  end type State
contains
  subroutine state_advance(self, dt)
    class(State), intent(inout) :: self
    real, intent(in) :: dt
    ! comment
    self%u = self%u + dt
  end subroutine state_advance

  subroutine Reset(self)
    class(State), intent(inout) :: self
    self%u = 0.0
  end subroutine Reset

  function Energy(s) result(e)
    type(State), intent(in) :: s
    real :: e
    e = s%u**2
  end function Energy
end module Physics

program main
  use Physics
  type(State) :: s
  call s%Advance(0.1)
end program main
